//! Native Vulkan trial with private game storage and separate Mesa caches.
use super::{Command, Path, Settings, Trial, fs, io};
use std::process::Stdio;

#[path = "trial_logs.rs"]
mod trial_logs;
pub(super) use trial_logs::TrialLogs;

fn copy_tree(source: &Path, dest: &Path) -> io::Result<()> {
    fs::create_dir_all(dest)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let target = dest.join(entry.file_name());
        if kind.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else if kind.is_file() {
            fs::copy(entry.path(), target)?;
        } else {
            return Err(io::Error::other(
                "Refusing links or special files in benchmark seed",
            ));
        }
    }
    Ok(())
}

fn matching_attempt(row: &str, attempt: &str) -> bool {
    attempt
        .strip_prefix(row)
        .and_then(|suffix| suffix.strip_prefix('-'))
        .and_then(|s| s.parse::<usize>().ok())
        .is_some_and(|index| (1..=100).contains(&index))
}

#[cfg(test)]
#[test]
fn warm_cache_must_belong_to_a_single_verified_attempt() {
    assert!(matching_attempt("row-006", "row-006-3"));
    for invalid in [
        "row-006-0",
        "row-007-1",
        "row-006-1/..",
        "row-006-101",
        "../gpu",
    ] {
        assert!(!matching_attempt("row-006", invalid));
    }
}

impl Trial {
    pub fn start(settings: &Settings, name: &str) -> io::Result<Self> {
        let root = settings.output.join(name);
        fs::create_dir(&root)?;
        for path in ["Config", "Profiles", "Saves/dev_hdd0/home", "Songs"] {
            copy_tree(&settings.seed.join(path), &root.join(path))?;
        }
        for path in [
            "play",
            "Cache/hdd1/cache",
            "Cache/Updates",
            "Cache/glyphs",
            "Saves/dev_hdd0/game",
            "gpu/spirv",
            "gpu/mesa",
        ] {
            fs::create_dir_all(root.join(path))?;
        }
        if settings.output != settings.control
            && let Some((row, _)) = name.rsplit_once('-')
            && row.starts_with("row-")
        {
            let source = &settings.control;
            let cold: crate::Report =
                serde_json::from_slice(&fs::read(source.join(format!("{row}.json")))?)?;
            if cold.error.is_some() || !matching_attempt(row, &cold.attempt) {
                return Err(io::Error::other(
                    "Cold run incomplete or missing attempt ID",
                ));
            }
            let gpu = source.join(cold.attempt).join("gpu");
            if !gpu.join("spirv").is_dir() || fs::read_dir(gpu.join("spirv"))?.next().is_none() {
                return Err(io::Error::other("Cold cache is empty"));
            }
            copy_tree(&gpu, &root.join("gpu"))?;
            fs::write(root.join("expected-song"), cold.metrics.song)?;
        }
        let mut game = Command::new(&settings.engine);
        let logs = TrialLogs::attach(&mut game, &root)?;
        game.arg("--disc")
            .current_dir(root.join("play"))
            .stdin(Stdio::null())
            .env("PS3_VFS_ROOT", &settings.disc)
            .env("PS3_DEV_FLASH", &settings.flash)
            .env("PS3_VERBOSE", "0")
            .env("SDL_VIDEODRIVER", "x11")
            .env("PS3_TITLE", "The Beatle Band benchmark");
        for (key, path) in [
            ("BAND_USER_ROOT", "."),
            ("BAND_UPDATE_DIR", "Cache/Updates"),
            ("BAND_GLYPH_DIR", "Cache/glyphs"),
            ("BAND_CONTROLS_FILE", "Config/controls.json"),
            ("BAND_PROFILE_FILE", "Profiles/profile.json"),
            ("BAND_SONGS_DIR", "Songs"),
            ("PS3_GAMEDATA_ROOT", "Saves"),
            ("PS3_HDD0_ROOT", "Saves/dev_hdd0"),
            ("PS3_HDD1_ROOT", "Cache/hdd1"),
            ("PS3RECOMP_SPIRV_CACHE", "gpu/spirv"),
            ("MESA_SHADER_CACHE_DIR", "gpu/mesa"),
            ("XDG_CACHE_HOME", "Cache"),
        ] {
            game.env(key, root.join(path));
        }
        for key in [
            "PS3RECOMP_VK_WINDOW",
            "PS3RECOMP_VK_GUEST_PROGRAMS",
            "PS3RECOMP_VK_DIRECT_PRESENT",
            "PS3RECOMP_RSX_SINGLE_PRESENT",
            "VK_DRAW_BATCH",
            "PS3RECOMP_FULLSCREEN",
            "BAND_VK_BATCH_TRACE",
            "BAND_BENCHMARK",
            "PS3_MUTE",
            "PS3_STDIO_UNBUFFERED",
            "GCM_FLIPCOUNT",
            "AUDIO_RATE",
            "SPU_INTERP_UNLIFTED",
        ] {
            game.env(key, "1");
        }
        Ok(Self {
            root,
            launcher: game.spawn()?,
            logs,
        })
    }

    pub fn finish(mut self) -> io::Result<()> {
        self.stop_and_drain()
    }

    fn stop_and_drain(&mut self) -> io::Result<()> {
        let _ = self.launcher.kill();
        self.launcher.wait()?;
        self.logs.drain()
    }
}

impl Drop for Trial {
    fn drop(&mut self) {
        if !self.logs.is_empty() {
            let _ = self.stop_and_drain();
        }
    }
}
