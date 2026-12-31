//! Drive Quickplay by validated screen changes and logical BandList indices.
//! A discovery pass covers every native window, including the top and bottom.
use std::{
    collections::BTreeSet,
    io,
    time::{Duration, Instant},
};

#[derive(Default)]
pub struct Catalog {
    pub count: usize,
    pub headers: BTreeSet<usize>,
    seen: BTreeSet<usize>,
}
impl Catalog {
    pub fn observe(&mut self, row: &str) -> io::Result<usize> {
        let mut fields = row.split_whitespace();
        let mut number = || {
            fields
                .next()
                .and_then(|v| v.parse::<usize>().ok())
                .ok_or_else(|| io::Error::other("Malformed list event"))
        };
        let (selected, count, first, slots) = (number()?, number()?, number()?, number()?);
        if !(1..=4096).contains(&count)
            || !(1..=64).contains(&slots)
            || first >= count
            || !(first..(first + slots).min(count)).contains(&selected)
            || (self.count != 0 && self.count != count)
        {
            return Err(io::Error::other("Inconsistent Quickplay list"));
        }
        self.count = count;
        self.seen.extend(first..(first + slots).min(count));
        if let Some(headers) = fields.next() {
            for header in headers.split(',') {
                let index = header.parse::<usize>().map_err(io::Error::other)?;
                if !(first..first + slots).contains(&index) {
                    return Err(io::Error::other("Invalid section index"));
                }
                // The last viewport can contain recycled action tokens
                // beyond the provider's logical end. They are never rows.
                if index < count {
                    self.headers.insert(index);
                }
            }
        }
        Ok(selected)
    }

    fn next(&self) -> Option<usize> {
        (0..self.count).find(|i| !self.seen.contains(i))
    }

    pub fn songs(&self) -> io::Result<Vec<usize>> {
        if self.count == 0
            || self.next().is_some()
            || self.headers.len() < 2
            || self.headers.len() == self.count
        {
            return Err(io::Error::other("Incomplete Quickplay catalog"));
        }
        Ok((0..self.count)
            .filter(|i| !self.headers.contains(i))
            .collect())
    }
}

pub struct Route {
    pub screen: String,
    pub catalog: Catalog,
    target: Option<usize>,
    selected: Option<usize>,
    next_action: Instant,
    attempts: u8,
    confirm: &'static str,
    pub confirmed: bool,
}

impl Route {
    pub fn new(target: Option<usize>) -> Self {
        Self {
            screen: String::new(),
            catalog: Catalog::default(),
            target,
            selected: None,
            next_action: Instant::now(),
            attempts: 0,
            confirm: "confirm",
            confirmed: false,
        }
    }

    /// Switch only after the host reports an active virtual receiver. Keep
    /// the boot sequence on Enter so its one-shot skip logic still applies.
    pub fn use_virtual_guitar(&mut self) {
        self.confirm = "guitar-confirm";
    }

    pub fn observe(&mut self, event: &str) -> io::Result<()> {
        if let Some(screen) = event.strip_prefix("screen ") {
            if screen != self.screen {
                self.screen = screen.to_owned();
                self.attempts = 0;
                let wait = match screen {
                    "save_screen" => 3100,
                    "song_select_screen" => 2000,
                    _ => 1350,
                };
                self.next_action = Instant::now() + Duration::from_millis(wait);
            }
        } else if let Some(row) = event.strip_prefix("list ") {
            let selected = self.catalog.observe(row)?;
            if self.selected != Some(selected) {
                self.attempts = 0;
            }
            self.selected = Some(selected);
        }
        Ok(())
    }

    pub fn discovered(&self) -> bool {
        self.target.is_none() && self.catalog.count > 0 && self.catalog.next().is_none()
    }

    pub fn command(&mut self) -> io::Result<Option<String>> {
        if Instant::now() < self.next_action {
            return Ok(None);
        }
        let keys = match self.screen.as_str() {
            "intro_movie_screen" | "splash_screen" | "save_screen" => "confirm".into(),
            "main_screen" | "main_screen_2" | "main_screen_3" => self.confirm.into(),
            "matchmaking_screen" if self.attempts == 0 => {
                if cfg!(target_os = "linux") && std::env::var_os("BAND_TOGGLE_NO_FAIL").is_some() {
                    "confirm select confirm start".into()
                } else {
                    format!("{0} {0} start", self.confirm)
                }
            }
            "matchmaking_screen" => "start".into(),
            "song_select_screen" => {
                let (Some(selected), Some(target)) =
                    (self.selected, self.target.or_else(|| self.catalog.next()))
                else {
                    return Ok(None);
                };
                if target >= self.catalog.count {
                    return Err(io::Error::other("Row outside catalog"));
                }
                if selected == target {
                    if self.confirmed
                        || self.target.is_none()
                        || self.catalog.headers.contains(&target)
                    {
                        return Err(io::Error::other(
                            "Selection did not resolve to a playable song",
                        ));
                    }
                    self.confirmed = true;
                    self.confirm.into()
                } else {
                    let direction = if target > selected { "down" } else { "up" };
                    vec![direction; target.abs_diff(selected).min(6)].join(" ")
                }
            }
            "qp_seldiff_screen" if self.confirmed => self.confirm.into(),
            _ => return Ok(None),
        };
        if self.attempts >= 3 {
            return Err(io::Error::other(format!(
                "Navigation stalled at {}",
                self.screen
            )));
        }
        self.attempts += 1;
        let delay = if keys == "confirm" || keys.contains("start") {
            4900
        } else {
            keys.split_whitespace().count() as u64 * 390 + 400
        };
        self.next_action = Instant::now() + Duration::from_millis(delay);
        Ok(Some(keys))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn virtual_guitar_owns_quickplay_but_preserves_boot_controls() -> io::Result<()> {
        let mut route = Route::new(Some(1));
        route.use_virtual_guitar();
        for (screen, expected) in [
            ("intro_movie_screen", "confirm"),
            ("main_screen", "guitar-confirm"),
            ("matchmaking_screen", "guitar-confirm guitar-confirm start"),
            ("song_select_screen", "guitar-confirm"),
            ("qp_seldiff_screen", "guitar-confirm"),
        ] {
            route.observe(&format!("screen {screen}"))?;
            if screen == "song_select_screen" {
                route.observe("list 1 4 0 4 0")?;
            }
            route.next_action = Instant::now();
            assert_eq!(route.command()?.as_deref(), Some(expected));
        }
        Ok(())
    }

    #[test]
    fn navigation_requires_a_verified_target_before_starting() -> io::Result<()> {
        let mut route = Route::new(Some(9));
        route.observe("screen song_select_screen")?;
        route.next_action = Instant::now();
        assert!(route.command()?.is_none());
        route.observe("list 3 12 0 8 0,1,2")?;
        assert_eq!(
            route.command()?.as_deref(),
            Some("down down down down down down")
        );
        route.observe("list 9 12 4 8 5")?;
        route.next_action = Instant::now();
        assert_eq!(route.command()?.as_deref(), Some("confirm"));
        route.next_action = Instant::now();
        assert!(route.command().is_err());
        route.observe("screen game_screen")?;
        route.next_action = Instant::now();
        assert!(route.command()?.is_none());
        Ok(())
    }

    #[test]
    fn never_activates_a_section_header() -> io::Result<()> {
        let mut route = Route::new(Some(5));
        route.observe("screen song_select_screen")?;
        route.observe("list 5 12 4 8 5")?;
        route.next_action = Instant::now();
        assert!(route.command().is_err());
        assert!(!route.confirmed);
        Ok(())
    }
    #[test]
    fn trailing_recycled_actions_do_not_block_the_last_song() -> io::Result<()> {
        let mut catalog = Catalog::default();
        assert_eq!(catalog.observe("53 55 47 9 48,55,48")?, 53);
        assert_eq!(catalog.observe("54 55 48 9 48,55,56")?, 54);
        assert_eq!(catalog.headers, BTreeSet::from([48]));
        assert!(!catalog.seen.contains(&55));
        assert!(catalog.observe("54 55 48 9 57").is_err());
        Ok(())
    }

    #[test]
    fn discovery_collects_overlapping_windows_and_excludes_headers() -> io::Result<()> {
        let mut catalog = Catalog::default();
        catalog.observe("4 8 3 5 5")?;
        assert!(catalog.songs().is_err());
        catalog.observe("1 8 0 5 0,1,2,2")?;
        assert_eq!(catalog.songs()?, [3, 4, 6, 7]);
        assert!(catalog.observe("2 9 0 4").is_err());
        assert!(catalog.observe("4 8 2 3 7").is_err());
        assert!(catalog.observe("4 8 2 0").is_err());
        Ok(())
    }
}
