//! Run isolated Quickplay trials serially. A completed report is the checkpoint.
mod drum_trial;
mod guitar_trial;
#[cfg(target_os = "linux")]
mod hardware;
mod metrics;
mod playback;
mod renderer;
mod replay;
mod route;
mod session;
mod suite;
mod vulkan;
use playback::Playback;
use serde::{Deserialize, Serialize};
use session::{Settings, Trial};
use std::{env, fs, io, path::Path};

#[derive(Serialize, Deserialize)]
struct Report {
    row: usize,
    #[serde(default)]
    attempt: String,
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
            .join(if cfg!(target_os = "linux") {
                "Profiles/profile.json"
            } else {
                "play/scratch/band-pipelines-v1/materials-v1.index"
            })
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
        control: output.clone(),
        output,
    })
}

fn attempt(settings: &Settings, target: Option<usize>) -> io::Result<(Playback, Option<String>)> {
    let name = target.map_or_else(|| "discovery".into(), |index| format!("row-{index:03}"));
    let stop = settings.control.join("STOP");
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
    #[cfg(not(target_os = "linux"))]
    let root = trial.root.clone();
    #[cfg(target_os = "linux")]
    trial.finish()?;
    #[cfg(not(target_os = "linux"))]
    drop(trial);
    #[cfg(not(target_os = "linux"))]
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
    let mut cold = suite::Suite::open(settings()?)?;
    let mut warm = if cfg!(target_os = "linux") && env::var_os("BAND_PAIRED").is_some() {
        let mut settings = cold.settings.clone();
        settings.output = cold.settings.output.join("warm");
        fs::create_dir_all(&settings.output)?;
        if fs::canonicalize(&settings.output)?.parent()
            != Some(fs::canonicalize(&cold.settings.output)?.as_path())
        {
            return Err(io::Error::other("Invalid paired output"));
        }
        Some(suite::Suite::open(settings)?)
    } else {
        None
    };
    let (catalog, error) = attempt(&cold.settings, None)?;
    if let Some(message) = error {
        return Err(io::Error::other(message));
    }
    cold.prepare(&catalog)?;
    if let Some(suite) = warm.as_mut() {
        suite.prepare(&catalog)?;
    }
    println!(
        "Scheduled {} songs, paired={}",
        catalog.rows.len(),
        warm.is_some()
    );
    let mut order: Vec<_> = catalog.rows.iter().copied().rev().collect();
    if let Ok(first) = env::var("BAND_FIRST_ROW") {
        let row = first.parse::<usize>().map_err(io::Error::other)?;
        let index = order
            .iter()
            .position(|&r| r == row)
            .ok_or_else(|| io::Error::other("First row is not playable"))?;
        order.swap(0, index);
    }
    for row in order {
        if let Some(song) = cold.run(row, None)?
            && let Some(suite) = warm.as_mut()
        {
            suite.run(row, Some(&song))?;
        }
    }
    let result = cold.finish(&catalog);
    if let Some(suite) = warm {
        suite.finish(&catalog)?;
    }
    result
}
