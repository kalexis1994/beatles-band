//! Reject mislabeled takes and windows where the native player did
//! not actually reach the requested preset.
use std::io;

fn field<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    line.split_whitespace()
        .find_map(|part| part.strip_prefix(key))
}
fn time(line: &str) -> Option<u32> {
    field(line, "ms=")?.parse().ok()
}

#[derive(Default)]
pub struct Evidence {
    held: Vec<(u32, u32)>,
    states: Vec<(u32, Option<u8>, bool)>,
    sweep: Option<bool>,
    restored: bool,
    directory: Vec<(u32, Option<bool>)>,
}

impl Evidence {
    pub fn observe(&mut self, line: &str) -> io::Result<()> {
        let invalid = || io::Error::new(io::ErrorKind::InvalidData, "Invalid guitar mix fixture");
        if line.starts_with("[benchmark] mix-track ") {
            let ms = time(line).ok_or_else(invalid)?;
            if field(line, "verified=") != Some("true") {
                return Err(invalid());
            }
            let index = field(line, "index=")
                .and_then(|s| s.parse().ok())
                .ok_or_else(invalid)?;
            if ms < 20000 {
                if field(line, "held=") != Some("true") {
                    return Err(invalid());
                }
                self.held.push((ms, index));
            } else {
                self.restored = true;
            }
        } else if line.starts_with("[benchmark] accessory ") {
            let sweep = match field(line, "test=") {
                Some("MixSweep") => true,
                Some("MixBypass") => false,
                _ => return Err(invalid()),
            };
            if self.sweep.replace(sweep).is_some_and(|old| old != sweep) {
                return Err(invalid());
            }
        } else if line.starts_with("[benchmark] guitar-fx ") {
            let ms = time(line).ok_or_else(invalid)?;
            let switch: u8 = field(line, "switch=")
                .and_then(|s| s.parse().ok())
                .ok_or_else(invalid)?;
            let active = field(line, "active=") == Some("true");
            let loaded = if line.contains("has_directory: true") {
                Some(true)
            } else if line.contains("has_directory: false") {
                Some(false)
            } else {
                None
            };
            self.directory.push((ms, loaded));
            let expected = format!(
                "preset: {}, gains: {active}, reverb: {active}",
                3 - i32::from(switch)
            );
            self.states.push((
                ms,
                (switch <= 4 && line.contains(&expected)).then_some(switch),
                active,
            ));
        }
        Ok(())
    }

    pub fn validate(&self) -> io::Result<u32> {
        let error = || {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "Incomplete mix trial or lost guitar track",
            )
        };
        let &(first, index) = self.held.first().ok_or_else(error)?;
        if first > 3000
            || !self.restored
            || self.sweep.is_none()
            || self.held.last().is_none_or(|v| v.0 < 19300)
            || self
                .held
                .windows(2)
                .any(|pair| pair[1].0.abs_diff(pair[0].0) > 750 || pair[1].1 != index)
            || self.states.windows(2).any(|pair| pair[1].0 < pair[0].0)
        {
            return Err(error());
        }
        Ok(index)
    }

    // Keep negative controls measurable even when a native bank is missing.
    pub fn bank_status(&self) -> &'static str {
        let Some(first) = self.directory.iter().rposition(|row| row.0 <= 4300) else {
            return "unverified";
        };
        let mut observed = self.directory[first..]
            .iter()
            .take_while(|row| row.0 < 19300);
        match self.directory[first].1 {
            Some(true) if observed.all(|row| row.1 == Some(true)) => {
                "directory present, routing unverified"
            }
            Some(false) if observed.all(|row| row.1 == Some(false)) => "no native effect directory",
            _ => "unverified or changed",
        }
    }

    pub fn switch(&self, start: u32, end: u32, position: u8) -> Option<u8> {
        let expected = if self.sweep? { position } else { 4 };
        let current = self.states.iter().rposition(|row| row.0 <= start)?;
        if start - self.states[current].0 > 1100 || self.states.last()?.0 < end {
            return None;
        }
        let stable = self.states[current..]
            .iter()
            .take_while(|row| row.0 < end)
            .all(|row| row.1 == Some(expected) && row.2 == (start >= 12000));
        stable.then_some(expected)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn negative_controls_do_not_imply_that_a_preset_reached_the_mixer() -> io::Result<()> {
        let mut evidence = Evidence::default();
        let event = "[benchmark] guitar-fx ms=4200 switch=1 active=true preset: 2, gains: true, reverb: true";
        evidence.observe(event)?;
        assert_eq!(evidence.bank_status(), "unverified or changed");
        evidence.observe(&format!("{event}, has_directory: false"))?;
        assert_eq!(evidence.bank_status(), "no native effect directory");
        evidence.observe(&format!(
            "{}, has_directory: true",
            event.replace("4200", "12100")
        ))?;
        assert_eq!(evidence.bank_status(), "unverified or changed");
        Ok(())
    }

    #[test]
    fn missing_track_wrong_preset_and_mid_window_changes_fail_closed() {
        let mut evidence = Evidence::default();
        assert!(evidence.validate().is_err());
        assert!(
            evidence
                .observe("[benchmark] mix-track ms=200 unavailable")
                .is_err()
        );
        evidence.sweep = Some(true);
        evidence.states = vec![(12030, Some(0), true), (13200, Some(0), true)];
        assert_eq!(evidence.switch(12300, 13000, 0), Some(0));
        assert_eq!(evidence.switch(12300, 13000, 1), None);
        evidence.states.insert(1, (12400, None, true));
        assert_eq!(evidence.switch(12300, 13000, 0), None);
    }
}
