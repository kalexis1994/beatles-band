//! A supervised hidden Windows process per trial. No mutations of the seed,
//! installed copy, normal saves, shader cache, or system audio settings.
#[cfg(target_os = "linux")]
#[path = "linux_session.rs"]
mod linux;
use std::{
    fs, io,
    path::{Path, PathBuf},
    process::{Child, Command},
};
#[cfg(not(target_os = "linux"))]
use std::{
    thread,
    time::{Duration, Instant},
};

#[derive(Clone)]
pub struct Settings {
    pub control: PathBuf,
    pub engine: PathBuf,
    pub seed: PathBuf,
    pub output: PathBuf,
    pub disc: PathBuf,
    pub flash: PathBuf,
}

#[cfg(not(target_os = "linux"))]
fn copy_tree(source: &Path, dest: &Path) -> io::Result<()> {
    let result = Command::new("robocopy.exe")
        .arg(source)
        .arg(dest)
        .args([
            "/E", "/XJ", "/R:1", "/W:1", "/MT:8", "/NFL", "/NDL", "/NJH", "/NJS", "/NP",
        ])
        .status()?;
    if matches!(result.code(), Some(0..=7)) {
        return Ok(());
    }
    Err(io::Error::other(format!(
        "Could not copy {} ({result})",
        source.display()
    )))
}

pub struct Trial {
    pub root: PathBuf,
    launcher: Child,
    #[cfg(target_os = "linux")]
    logs: linux::TrialLogs,
}

/// Retain per-song additions, driver data, traces and pipeline recipes.
/// Delete only duplicates from this newly created trial after the host exits.
#[cfg(not(target_os = "linux"))]
pub fn release_copies(settings: &Settings, root: &Path) -> io::Result<()> {
    let root = fs::canonicalize(root)?;
    if root.parent() != Some(fs::canonicalize(&settings.output)?.as_path()) {
        return Err(io::Error::other("Trial outside the output directory"));
    }
    for path in [
        "play/scratch/rsx_shader_cache_v2",
        "Songs",
        "play/scratch/band-pipelines-v1",
    ] {
        let directory = fs::canonicalize(root.join(path))?;
        if !directory.starts_with(&root) {
            return Err(io::Error::other("Unexpected trial link"));
        }
        for file in fs::read_dir(settings.seed.join(path))? {
            let file = file?;
            if !file.file_type()?.is_file() {
                continue;
            }
            let name = file.file_name();
            if path.ends_with("band-pipelines-v1") && name != "materials-v1.index" {
                continue;
            }
            if path == "Songs" && file.path().extension().is_none_or(|ext| ext != "zip") {
                continue;
            }
            let copy = directory.join(name);
            if copy.is_file() && fs::metadata(&copy)?.len() == file.metadata()?.len() {
                fs::remove_file(copy)?;
            }
        }
    }
    Ok(())
}

impl Trial {
    #[cfg(not(target_os = "linux"))]
    pub fn start(settings: &Settings, name: &str) -> io::Result<Self> {
        let root = settings.output.join(name);
        fs::create_dir(&root)?;
        let source = &settings.seed;
        for path in [
            "Config",
            "Profiles",
            "Saves/dev_hdd0/home",
            "Songs",
            "play/scratch/rsx_shader_cache_v2",
        ] {
            copy_tree(&source.join(path), &root.join(path))?;
        }
        for path in [
            "Saves/dev_hdd0/game",
            "Cache/hdd1/cache",
            "Cache/Updates",
            "Cache/glyphs",
            "play/scratch/band-pipelines-v1",
        ] {
            fs::create_dir_all(root.join(path))?;
        }
        let index = "play/scratch/band-pipelines-v1/materials-v1.index";
        fs::copy(source.join(index), root.join(index))?;
        // Device pipelines created before the first screen are part of
        // the pristine seed. Never copy song directories or JSON recipes.
        let library = "play/scratch/band-pipelines-v1/driver-library.bin";
        if source.join(library).is_file() {
            fs::copy(source.join(library), root.join(library))?;
        }
        let active = "Modules/v1/active.sha256";
        let hash = fs::read_to_string(source.join(active))?;
        let hash = hash.trim();
        if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(io::Error::other("Invalid module identifier"));
        }
        let module = format!("Modules/v1/{hash}/TheBeatleBand.Game.dll");
        fs::create_dir_all(root.join("Modules/v1").join(hash))?;
        fs::copy(source.join(active), root.join(active))?;
        fs::hard_link(source.join(&module), root.join(&module))
            .or_else(|_| fs::copy(source.join(&module), root.join(&module)).map(|_| ()))?;
        let mut cmd = Command::new("pwsh.exe");
        cmd.current_dir(&root)
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-WindowStyle",
                "Hidden",
                "-Command",
                include_str!("launch.ps1"),
            ])
            .env("BENCHMARK_ENGINE", &settings.engine)
            .env("BENCHMARK_PARENT", std::process::id().to_string())
            .env("PS3_VFS_ROOT", &settings.disc)
            .env("PS3_DEV_FLASH", &settings.flash)
            .env("BAND_USER_ROOT", &root)
            .env_remove("BAND_NO_DISC_SHADERS")
            .env_remove("RSX_SHADER_CACHE_DIR");
        for (key, dir) in [
            ("BAND_GLYPH_DIR", "Cache/glyphs"),
            ("BAND_CONTROLS_FILE", "Config/controls.json"),
            ("BAND_PROFILE_FILE", "Profiles/profile.json"),
            ("BAND_SONGS_DIR", "Songs"),
            ("BAND_UPDATE_DIR", "Cache/Updates"),
            ("PS3_GAMEDATA_ROOT", "Saves"),
            ("PS3_HDD0_ROOT", "Saves/dev_hdd0"),
            ("PS3_HDD1_ROOT", "Cache/hdd1"),
        ] {
            cmd.env(key, root.join(dir));
        }
        for key in [
            "PS3_MUTE",
            "GCM_FLIPCOUNT",
            "SPU_INTERP_UNLIFTED",
            "RSX_LIVE_DRAW",
            "PAD_NO_KEYBOARD",
            "BAND_PIPELINE_TRACE",
            "BAND_BENCHMARK",
            "AUDIO_RATE",
        ] {
            cmd.env(key, "1");
        }
        cmd.env("PS3_VERBOSE", "0")
            .env("PS3_TITLE", "The Beatle Band - Benchmark");
        Ok(Self {
            root,
            launcher: cmd.spawn()?,
        })
    }

    pub fn running(&mut self) -> io::Result<bool> {
        self.launcher.try_wait().map(|status| status.is_none())
    }

    pub fn send(&self, actions: &str) -> io::Result<()> {
        let dir = self.root.join("play");
        let channel = dir.join("benchmark.keys");
        if channel.exists() {
            return Err(io::Error::other("Previous command was not consumed"));
        }
        let pending = dir.join("benchmark.pending");
        fs::write(&pending, actions)?;
        fs::rename(pending, channel)
    }
}

#[cfg(not(target_os = "linux"))]
impl Drop for Trial {
    fn drop(&mut self) {
        let _ = fs::write(self.root.join("stop"), "");
        let start = Instant::now();
        while self.running().unwrap_or(false) && start.elapsed() < Duration::from_secs(15) {
            thread::sleep(Duration::from_millis(100));
        }
        if self.running().unwrap_or(true) {
            // Never overlap an unresponsive process with another trial.
            let _ = self.launcher.wait();
        }
    }
}
