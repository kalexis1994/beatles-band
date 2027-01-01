use crate::{metrics::Metrics, route::Route, session::Trial};
use std::{
    fs,
    io::{self, BufRead, BufReader},
    path::Path,
    thread,
    time::{Duration, Instant},
};

#[derive(Default)]
pub struct Playback {
    pub metrics: Metrics,
    pub guitar: crate::guitar_trial::Trace,
    pub result_screen: String,
    awaiting_drums: bool,
    pub rows: Vec<usize>,
    pub imports: Vec<String>,
}

fn valid_symbol(name: &str) -> bool {
    (1..64).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

impl Playback {
    pub fn observe_input(&mut self, line: &str, started: bool) -> io::Result<()> {
        self.guitar.observe(line, &mut self.metrics.guitar)?;
        let Some((_, event)) = line.split_once("[benchmark] drum-") else {
            return Ok(());
        };
        if !started {
            return Ok(());
        }
        if event == "coverage-start" {
            if self.awaiting_drums || !self.result_screen.is_empty() {
                return Err(io::Error::other("Unexpected drum trial start"));
            }
            self.awaiting_drums = true;
        } else if let Some(summary) = event.strip_prefix("coverage ")
            && self.awaiting_drums
        {
            let drums = self
                .metrics
                .drums
                .as_mut()
                .filter(|d| d.meter.is_some())
                .ok_or_else(|| io::Error::other("Missing drum meter"))?;
            drums.coverage = Some(crate::drum_trial::Coverage::parse(summary)?);
            self.awaiting_drums = false;
        } else if self.result_screen.is_empty()
            && (event.starts_with("strike ") || event.starts_with("fx "))
        {
            self.metrics
                .drums
                .get_or_insert_with(Default::default)
                .observe(event);
        }
        Ok(())
    }

    pub fn pending_input(&self) -> bool {
        self.awaiting_drums || self.guitar.pending(&self.metrics.guitar)
    }

    pub fn verify_end(&self) -> io::Result<()> {
        if self.result_screen != "coop_endgame_screen" {
            return Err(io::Error::other(format!(
                "Unexpected end screen {}",
                self.result_screen
            )));
        }
        if self.metrics.last_note_ms <= 10_000.
            || self.metrics.frames == 0
            || !valid_symbol(&self.metrics.song)
        {
            return Err(io::Error::other("Missing gameplay telemetry"));
        }
        Ok(())
    }

    pub fn run(&mut self, trial: &mut Trial, stop: &Path, target: Option<usize>) -> io::Result<()> {
        #[cfg(target_os = "linux")]
        let mut hardware = crate::hardware::Monitor::start(&trial.root)?;
        self.guitar.required =
            cfg!(windows) && std::env::var("BAND_GUITAR_TRIAL").as_deref() == Ok("1");
        let mut route = Route::new(target);
        let mut started = None;
        let launch = Instant::now();
        let mut last_note = Instant::now();
        let mut last_progress = Instant::now();
        let path = trial.root.join("stderr.log");
        while !path.exists() {
            if !trial.running()? || launch.elapsed().as_secs() > 45 {
                return Err(io::Error::other("Host did not open the log"));
            }
            thread::sleep(Duration::from_millis(120));
        }
        let mut log = BufReader::new(fs::File::open(path)?);
        let mut bytes = Vec::new();
        let mut unchanged = false;
        loop {
            if stop.exists() {
                return Err(io::Error::new(io::ErrorKind::Interrupted, "Stop requested"));
            }
            if !trial.running()? {
                return Err(io::Error::other("Unexpected game exit"));
            }
            if launch.elapsed().as_secs() > 1200
                || (started.is_none() && launch.elapsed().as_secs() > 360)
            {
                return Err(io::Error::other(format!("Timed out at {}", route.screen)));
            }
            if started.is_some() && last_note.elapsed().as_secs() > 35 {
                return Err(io::Error::other(format!(
                    "Song clock stopped at {}",
                    route.screen
                )));
            }
            #[cfg(target_os = "linux")]
            hardware.sample(self.metrics.frames, self.metrics.last_note_ms, stop)?;
            if log.read_until(b'\n', &mut bytes)? == 0 {
                if route.discovered() {
                    self.rows = route.catalog.songs()?;
                    return Ok(());
                }
                if let Some(keys) = route.command()? {
                    trial.send(&keys)?;
                }
                if last_progress.elapsed().as_secs() > 5 {
                    fs::write(
                        trial.root.join("progress.txt"),
                        format!(
                            "{} {} {:.0} ms, {} frames, {} over 100 ms\n",
                            route.screen,
                            self.metrics.song,
                            self.metrics.last_note_ms,
                            self.metrics.frames,
                            self.metrics.over_100_ms
                        ),
                    )?;
                    last_progress = Instant::now();
                }
                thread::sleep(Duration::from_millis(100));
                continue;
            }
            if bytes.len() > 65536 {
                return Err(io::Error::other("Oversized trace record"));
            }
            if bytes.last() != Some(&b'\n') {
                continue;
            }
            let text = String::from_utf8_lossy(&bytes);
            let line = text.trim();
            self.observe_input(line, started.is_some())?;
            if started.is_none() {
                self.metrics.renderer.observe(line);
                if line.starts_with("[guitar] virtual port=1 model=") {
                    route.use_virtual_guitar();
                }
            }
            if let Some((_, event)) = line.split_once("[benchmark] ") {
                route.observe(event)?;
                if route.screen == "game_screen" && started.is_none() {
                    if !route.confirmed || self.metrics.song.is_empty() {
                        return Err(io::Error::other(
                            "No verified song symbol at gameplay entry",
                        ));
                    }
                    let expected = trial.root.join("expected-song");
                    if expected.exists() && fs::read_to_string(expected)? != self.metrics.song {
                        return Err(io::Error::other(
                            "Cold and warm trials selected different songs",
                        ));
                    }
                    fs::write(trial.root.join("play/benchmark.playing"), "")?;
                    started = Some(Instant::now());
                    last_note = Instant::now();
                    println!("Playing {}", self.metrics.song);
                } else if started.is_some() && route.screen != "game_screen" {
                    self.result_screen = route.screen.clone();
                    self.verify_end()?;
                    if !self.pending_input() {
                        return Ok(());
                    }
                }
            } else if let Some((_, song)) = line.split_once("[pipeline-trace] song=") {
                if !valid_symbol(song)
                    || (!self.metrics.song.is_empty() && self.metrics.song != song)
                {
                    return Err(io::Error::other("Song identity changed"));
                }
                self.metrics.song = song.into();
            } else if let Some(import) = line.strip_prefix("[songs] Quickplay ") {
                if import.ends_with(" - Published")
                    && let Some(symbol) = import.split_whitespace().next()
                {
                    self.imports.push(symbol.to_owned());
                }
            } else if line.contains("[materials] unchanged") {
                unchanged = true;
            } else if line.contains("[pipelines] ready=")
                && (!unchanged || !line.contains("songs=0 ") || !line.contains("failed=0 "))
            {
                return Err(io::Error::other(
                    "Seed is stale or contains learned pipelines",
                ));
            } else if started.is_some() && self.result_screen.is_empty() {
                let previous = self.metrics.last_note_ms;
                self.metrics.sample(line);
                if self.metrics.last_note_ms > previous {
                    last_note = Instant::now();
                }
            }
            bytes.clear();
        }
    }
}
