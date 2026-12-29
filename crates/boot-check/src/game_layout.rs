use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

pub struct GameLayout {
    pub executable: PathBuf,
    pub elf: PathBuf,
    pub media: PathBuf,
    pub storage: PathBuf,
}

fn require_file(path: &Path) -> io::Result<()> {
    if path.is_file() {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("Missing file: {}", path.display()),
        ))
    }
}

fn validate_disc(root: &Path) -> io::Result<()> {
    let disc = root.join("PS3_GAME");
    let archives = disc.join("USRDIR/gen");
    require_file(&disc.join("PARAM.SFO"))?;
    require_file(&archives.join("main_ps3.hdr"))?;
    for index in 0..10 {
        require_file(&archives.join(format!("main_ps3_{index}.ark")))?;
    }
    Ok(())
}

impl GameLayout {
    pub fn prepare(workspace: &Path) -> io::Result<Self> {
        let executable = workspace
            .join("build/bles00532/optimized")
            .join(if cfg!(windows) {
                "The Beatles Rock Band.exe"
            } else {
                "MyGameRecomp"
            });
        #[cfg(not(windows))]
        require_file(&workspace.join("local/EBOOT.ELF"))?;
        Self::prepare_for(workspace, executable)
    }

    pub(crate) fn prepare_for(workspace: &Path, executable: PathBuf) -> io::Result<Self> {
        let media = workspace.join("local/bles00532");
        let elf = workspace.join("local/EBOOT.ELF");
        require_file(&executable)?;
        validate_disc(&media.join("disc"))?;
        let storage = crate::user_data::prepare(&media)?;
        Ok(Self {
            executable,
            elf,
            media,
            storage,
        })
    }

    pub fn game_command(&self) -> Command {
        #[cfg(windows)]
        let source = std::ffi::OsStr::new("--disc");
        #[cfg(not(windows))]
        let source = self.elf.as_os_str();
        self.command_with_source(source)
    }

    pub(crate) fn command_with_source(&self, source: &std::ffi::OsStr) -> Command {
        let mut game = Command::new(&self.executable);
        game.arg(source)
            .env(
                "BAND_UPDATE_DIR",
                self.storage.join("Cache").join("Updates"),
            )
            .env("BAND_GLYPH_DIR", self.storage.join("Cache/glyphs"))
            .env(
                "BAND_CONTROLS_FILE",
                self.storage.join("Config/controls.json"),
            )
            .env(
                "BAND_PROFILE_FILE",
                self.storage.join("Profiles/profile.json"),
            )
            .env("BAND_SONGS_DIR", self.storage.join("Songs"))
            .env("PS3_VFS_ROOT", self.media.join("disc"))
            .env("PS3_GAMEDATA_ROOT", self.storage.join("Saves"))
            .env("PS3_HDD0_ROOT", self.storage.join("Saves/dev_hdd0"))
            .env("PS3_HDD1_ROOT", self.storage.join("Cache/hdd1"))
            .env("PS3_DEV_FLASH", self.media.join("flash"))
            .env("PS3_TITLE", "The Beatle Band - Boot test")
            .env("GCM_FLIPCOUNT", "1")
            .env("AUDIO_RATE", "1")
            .env("PS3_VERBOSE", "0")
            // Mixer plugins are loaded at runtime at relocated SPU addresses.
            .env("SPU_INTERP_UNLIFTED", "1");
        #[cfg(windows)]
        game.env("RSX_LIVE_DRAW", "1").env("PAD_NO_KEYBOARD", "1");
        game
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn installed_disc_checks_archives_without_a_guest_executable() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let disc = root.path().join("PS3_GAME");
        let archives = disc.join("USRDIR/gen");
        std::fs::create_dir_all(&archives)?;
        std::fs::write(disc.join("PARAM.SFO"), [])?;
        std::fs::write(archives.join("main_ps3.hdr"), [])?;
        for index in 0..10 {
            std::fs::write(archives.join(format!("main_ps3_{index}.ark")), [])?;
        }
        validate_disc(root.path())?;
        std::fs::remove_file(archives.join("main_ps3_7.ark"))?;
        assert!(validate_disc(root.path()).is_err());
        Ok(())
    }

    #[test]
    fn enables_movie_playback_and_limits_per_wait_logging() {
        let layout = GameLayout {
            media: "test-media".into(),
            storage: PathBuf::from("test-storage"),
            executable: PathBuf::from("runner"),
            elf: PathBuf::from("synthetic.elf"),
        };
        let command = layout.game_command();
        #[cfg(windows)]
        assert!(command.get_args().eq(["--disc"]));
        for (name, expected) in [
            ("SPU_INTERP_UNLIFTED", "1"),
            ("PS3_VERBOSE", "0"),
            ("AUDIO_RATE", "1"),
            #[cfg(windows)]
            ("RSX_LIVE_DRAW", "1"),
        ] {
            assert!(command.get_envs().any(|(key, value)| {
                key == name && value == Some(std::ffi::OsStr::new(expected))
            }));
        }
    }

    #[test]
    fn assigns_distinct_roots_to_the_child_process() {
        let storage = PathBuf::from("test-storage");
        let layout = GameLayout {
            media: "test-media".into(),
            storage: storage.clone(),
            executable: PathBuf::from("runner"),
            elf: PathBuf::from("synthetic.elf"),
        };
        let command = layout.game_command();
        for (variable, folder) in [
            ("PS3_GAMEDATA_ROOT", "Saves"),
            ("PS3_HDD0_ROOT", "Saves/dev_hdd0"),
            ("PS3_HDD1_ROOT", "Cache/hdd1"),
            ("BAND_UPDATE_DIR", "Cache/Updates"),
            ("BAND_GLYPH_DIR", "Cache/glyphs"),
            ("BAND_CONTROLS_FILE", "Config/controls.json"),
            ("BAND_PROFILE_FILE", "Profiles/profile.json"),
            ("BAND_SONGS_DIR", "Songs"),
        ] {
            let value = command
                .get_envs()
                .find(|(name, _)| *name == variable)
                .and_then(|(_, value)| value);
            assert_eq!(value.map(Path::new), Some(storage.join(folder).as_path()));
        }
        for (variable, folder) in [("PS3_VFS_ROOT", "disc"), ("PS3_DEV_FLASH", "flash")] {
            assert!(command.get_envs().any(|(name, value)| name == variable
                && value == Some(layout.media.join(folder).as_os_str())));
        }
    }
}
