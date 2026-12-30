//! A locked report directory for one cache condition.
use crate::{Playback, Report, Settings, attempt, json};
use std::{
    collections::BTreeSet,
    fs,
    io::{self, Write},
};
pub struct Suite {
    pub settings: Settings,
    _lock: fs::File,
    csv: Option<fs::File>,
    verified: BTreeSet<String>,
    failed: Vec<usize>,
    stutters: Vec<usize>,
    consecutive_failures: usize,
}
impl Suite {
    pub fn open(settings: Settings) -> io::Result<Self> {
        let root = &settings.output;
        let lock = fs::File::options()
            .create(true)
            .write(true)
            .truncate(false)
            .open(root.join("suite.lock"))?;
        lock.try_lock()
            .map_err(|_| io::Error::other("Suite already running"))?;
        Ok(Self {
            settings,
            _lock: lock,
            csv: None,
            verified: BTreeSet::new(),
            failed: Vec::new(),
            stutters: Vec::new(),
            consecutive_failures: 0,
        })
    }
    pub fn prepare(&mut self, catalog: &Playback) -> io::Result<()> {
        let settings = &self.settings;
        let root = &settings.output;
        let plan = root.join("catalog.json");
        let identity = (
            &catalog.rows,
            &catalog.imports,
            &settings.engine,
            &settings.seed,
            &settings.disc,
        );
        if plan.exists() && fs::read(&plan)? != serde_json::to_vec_pretty(&identity)? {
            return Err(io::Error::other(
                "Catalog changed. Choose a fresh output folder",
            ));
        }
        if !plan.exists() {
            json(&plan, &identity)?;
        }
        if self.settings.output != self.settings.control {
            fs::write(root.join("active.txt"), "Waiting for cold playback")?;
        }
        let mut csv = fs::File::create(root.join("summary.csv"))?;
        writeln!(
            csv,
            "row,song,status,note_ms,frames,fps,p95_ms,p99_ms,max_ms,over_50_ms,over_100_ms,shader_compiles,pipeline_misses"
        )?;
        self.csv = Some(csv);
        Ok(())
    }
    pub fn run(&mut self, row: usize, expected: Option<&str>) -> io::Result<Option<String>> {
        let settings = &self.settings;
        let root = &settings.output;
        let csv = self
            .csv
            .as_mut()
            .ok_or_else(|| io::Error::other("Catalog has not been prepared"))?;
        let verified = &mut self.verified;
        let file = root.join(format!("row-{row:03}.json"));
        let mut result: Report = if file.exists() {
            serde_json::from_slice(&fs::read(&file)?)?
        } else {
            Report {
                row,
                attempt: String::new(),
                screen: String::new(),
                error: Some("Pending".into()),
                metrics: crate::metrics::Metrics::default(),
            }
        };
        if result.error.is_some() {
            let (playback, error) = attempt(settings, Some(row))?;
            result = Report {
                row,
                attempt: fs::read_to_string(root.join("active.txt"))?,
                screen: playback.result_screen,
                error,
                metrics: playback.metrics,
            };
            if verified.contains(&result.metrics.song) {
                result.error = Some("Duplicate song".into());
            }
            json(&file, &result)?;
        }
        let m = &result.metrics;
        if result.row != row
            || result.error.is_none() && expected.is_some_and(|song| song != m.song)
        {
            return Err(io::Error::other(
                "Stored row does not match the selected song",
            ));
        }
        let ok = result.error.is_none() && verified.insert(m.song.clone());
        self.consecutive_failures = if ok { 0 } else { self.consecutive_failures + 1 };
        if !ok {
            self.failed.push(row);
        } else if m.over_50_ms > 0 {
            self.stutters.push(row);
        }
        let status = if ok { "complete" } else { "failed" };
        let peak = m.peaks.first().map_or(0., |p| p.interval_ms);
        writeln!(
            csv,
            "{row},{},{status},{:.0},{},{:.2},{:.2},{:.2},{peak:.2},{},{},{},{}",
            m.song,
            m.last_note_ms,
            m.frames,
            m.fps,
            m.p95_ms,
            m.p99_ms,
            m.over_50_ms,
            m.over_100_ms,
            m.shader_compiles,
            m.pipeline_misses
        )?;
        csv.flush()?;
        if self.consecutive_failures >= 3 {
            return Err(io::Error::other(
                "Three consecutive failed trials, check logs before resuming",
            ));
        }
        println!(
            "Row {row}: {status}, {:.1} FPS, {peak:.1} ms worst, {} over 50 ms, {} over 100 ms",
            m.fps, m.over_50_ms, m.over_100_ms
        );

        Ok(ok.then(|| m.song.clone()))
    }
    pub fn finish(self, catalog: &Playback) -> io::Result<()> {
        let Self {
            settings,
            verified,
            failed,
            stutters,
            ..
        } = self;
        let root = &settings.output;
        let missing: Vec<_> = catalog
            .imports
            .iter()
            .filter(|id| !verified.contains(*id))
            .collect();
        let summary = format!(
            "{} complete, rows over 50 ms {stutters:?}, failed rows {failed:?}, missing imports {missing:?}",
            verified.len()
        );
        fs::write(root.join("active.txt"), &summary)?;
        println!("{summary}");
        if failed.is_empty() && missing.is_empty() {
            Ok(())
        } else {
            Err(io::Error::other("Incomplete suite"))
        }
    }
}
