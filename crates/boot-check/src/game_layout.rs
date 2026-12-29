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

impl GameLayout {
    pub fn prepare(workspace: &Path) -> io::Result<Self> {
        let executable = workspace
            .join("build/bles00532/optimized")
            .join(format!("MyGameRecomp{}", std::env::consts::EXE_SUFFIX));
        Self::prepare_for(workspace, executable)
    }

    pub(crate) fn prepare_for(workspace: &Path, executable: PathBuf) -> io::Result<Self> {
        let media = workspace.join("local/bles00532");
        let elf = workspace.join("local/EBOOT.ELF");
        let disc = media.join("disc/PS3_GAME");
        let archives = disc.join("USRDIR/gen");
        require_file(&executable)?;
        require_file(&elf)?;
        require_file(&disc.join("PARAM.SFO"))?;
        require_file(&archives.join("main_ps3.hdr"))?;
        for index in 0..10 {
            require_file(&archives.join(format!("main_ps3_{index}.ark")))?;
        }
        let storage = crate::user_data::prepare(&media)?;
        Ok(Self {
            executable,
            elf,
            media,
            storage,
        })
    }

    pub fn game_command(&self) -> Command {
        let mut game = Command::new(&self.executable);
        game.arg(&self.elf)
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
    fn enables_movie_playback_and_limits_per_wait_logging() {
        let layout = GameLayout {
            media: "test-media".into(),
            storage: PathBuf::from("test-storage"),
            executable: PathBuf::from("runner"),
            elf: PathBuf::from("synthetic.elf"),
        };
        let command = layout.game_command();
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
