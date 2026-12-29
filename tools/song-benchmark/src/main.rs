//! Run isolated Quickplay trials serially. A completed report is the checkpoint.
mod metrics;
mod playback;
mod renderer;
mod replay;
mod route;
mod session;
use playback::Playback;
use serde::{Deserialize, Serialize};
use session::{Settings, Trial};
use std::{
    collections::BTreeSet,
    env, fs,
    io::{self, Write},
    path::Path,
};

#[derive(Serialize, Deserialize)]
struct Report {
    row: usize,
    screen: String,
    error: Option<String>,
    metrics: metrics::Metrics,
}

fn json(path: &Path, value: &impl Serialize) -> io::Result<()> {
    let pending = path.with_extension("pending");
    fs::write(&pending, serde_json::to_vec_pretty(value)?)?;
    fs::rename(pending, path)
}

fn settings() -> io::Result<Settings> {
    let mut args = env::args_os().skip(1);
    let mut next = || {
        args.next()
            .ok_or_else(|| io::Error::other("Usage: song-benchmark ENGINE SEED DISC FLASH OUTPUT"))
    };
    let engine = std::path::absolute(next()?)?;
    let seed = std::path::absolute(next()?)?;
    let disc = std::path::absolute(next()?)?;
    let flash = std::path::absolute(next()?)?;
    let output = next()?;
    if args.next().is_some()
        || !engine.is_file()
        || !disc.join("PS3_GAME/USRDIR/gen").is_dir()
        || !seed
            .join("play/scratch/band-pipelines-v1/materials-v1.index")
            .is_file()
    {
        return Err(io::Error::other(
            "Expected a profiling engine, mounted disc, and prepared seed",
        ));
    }
    fs::create_dir_all(&output)?;
    let output = std::path::absolute(output)?;
    let resolved = fs::canonicalize(&output)?;
    if resolved.starts_with(fs::canonicalize(&seed)?)
        || resolved.starts_with(fs::canonicalize(&disc)?)
        || resolved.starts_with(fs::canonicalize(&flash)?)
    {
        return Err(io::Error::other(
            "Output must be separate from input directories",
        ));
    }
    Ok(Settings {
        engine,
        seed,
        disc,
        flash,
        output,
    })
}

fn attempt(settings: &Settings, target: Option<usize>) -> io::Result<(Playback, Option<String>)> {
    let name = target.map_or_else(|| "discovery".into(), |index| format!("row-{index:03}"));
    let stop = settings.output.join("STOP");
    if stop.exists() {
        return Err(io::Error::new(io::ErrorKind::Interrupted, "Stop requested"));
    }
    let attempt = (1..=100)
        .map(|n| format!("{name}-{n}"))
        .find(|n| !settings.output.join(n).exists())
        .ok_or_else(|| io::Error::other("No unused attempt directory"))?;
    println!("Starting {attempt}");
    fs::write(settings.output.join("active.txt"), &attempt)?;
    let mut trial = Trial::start(settings, &attempt)?;
    let mut playback = Playback::default();
    let outcome = playback.run(&mut trial, &stop, target);
    let root = trial.root.clone();
    drop(trial);
    session::release_copies(settings, &root)?;
    playback.metrics.finish();
    if stop.exists() {
        return Err(io::Error::new(io::ErrorKind::Interrupted, "Stop requested"));
    }
    let error = outcome.err().map(|e| e.to_string());
    if let Some(message) = &error {
        println!("{attempt} failed: {message}");
    }
    Ok((playback, error))
}

fn main() -> io::Result<()> {
    if env::args_os().nth(1).is_some_and(|arg| arg == "--replay") {
        let path = env::args_os()
            .nth(2)
            .ok_or_else(|| io::Error::other("Expected a trial log"))?;
        let report = replay::read(io::BufReader::new(fs::File::open(path)?))?;
        serde_json::to_writer_pretty(io::stdout(), &report)?;
        return Ok(());
    }
    let settings = settings()?;
    let root = &settings.output;
    let lock = fs::File::options()
        .create(true)
        .write(true)
        .truncate(false)
        .open(root.join("suite.lock"))?;
    lock.try_lock()
        .map_err(|_| io::Error::other("Suite already running"))?;
    let (catalog, error) = attempt(&settings, None)?;
    if let Some(message) = error {
        return Err(io::Error::other(message));
    }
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
    println!(
        "Scheduled {} rows, published imports {:?}",
        catalog.rows.len(),
        catalog.imports
    );
    let mut csv = fs::File::create(root.join("summary.csv"))?;
    writeln!(
        csv,
        "row,song,status,note_ms,frames,fps,p95_ms,p99_ms,max_ms,over_50_ms,over_100_ms,shader_compiles,pipeline_misses"
    )?;
    let mut verified = BTreeSet::new();
    let mut failed = Vec::new();
    let mut stutters = Vec::new();
    for &row in catalog.rows.iter().rev() {
        let file = root.join(format!("row-{row:03}.json"));
        let mut result: Report = if file.exists() {
            serde_json::from_slice(&fs::read(&file)?)?
        } else {
            Report {
                row,
                screen: String::new(),
                error: Some("Pending".into()),
                metrics: metrics::Metrics::default(),
            }
        };
        if result.error.is_some() {
            let (playback, error) = attempt(&settings, Some(row))?;
            result = Report {
                row,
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
        let ok = result.error.is_none() && verified.insert(m.song.clone());
        if !ok {
            failed.push(row);
        } else if m.over_50_ms > 0 {
            stutters.push(row);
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
        println!(
            "Row {row}: {status}, {:.1} FPS, {peak:.1} ms worst, {} over 50 ms, {} over 100 ms",
            m.fps, m.over_50_ms, m.over_100_ms
        );
    }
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
