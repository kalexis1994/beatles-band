use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

pub struct GameLayout {
    pub executable: PathBuf,
    pub elf: PathBuf,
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
        let storage = workspace.join("local/bles00532");
        let executable = workspace
            .join("build/bles00532/native")
            .join(format!("MyGameRecomp{}", std::env::consts::EXE_SUFFIX));
        let elf = workspace.join("local/EBOOT.ELF");
        let disc = storage.join("disc/PS3_GAME");
        let archives = disc.join("USRDIR/gen");
        require_file(&executable)?;
        require_file(&elf)?;
        require_file(&disc.join("PARAM.SFO"))?;
        require_file(&archives.join("main_ps3.hdr"))?;
        for index in 0..10 {
            require_file(&archives.join(format!("main_ps3_{index}.ark")))?;
        }
        for directory in [
            "hdd0/game",
            "hdd0/home/00000001/savedata",
            "hdd1/cache",
            "flash",
            "runs",
        ] {
            fs::create_dir_all(storage.join(directory))?;
        }
        Ok(Self {
            executable,
            elf,
            storage,
        })
    }

    pub fn game_command(&self) -> Command {
        let mut game = Command::new(&self.executable);
        game.arg(&self.elf)
            .env("PS3_VFS_ROOT", self.storage.join("disc"))
            .env("PS3_HDD0_ROOT", self.storage.join("hdd0"))
            .env("PS3_HDD1_ROOT", self.storage.join("hdd1"))
            .env("PS3_DEV_FLASH", self.storage.join("flash"))
            .env("PS3_TITLE", "BLES00532 - Boot test")
            .env("FS_CALLER", "1")
            .env("GCM_FLIPCOUNT", "1")
            .env("PS3_HLE_TRACE", "2500");
        game
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn assigns_distinct_roots_to_the_child_process() {
        let storage = PathBuf::from("test-storage");
        let layout = GameLayout {
            storage: storage.clone(),
            executable: PathBuf::from("runner"),
            elf: PathBuf::from("synthetic.elf"),
        };
        let command = layout.game_command();
        for (variable, folder) in [
            ("PS3_VFS_ROOT", "disc"),
            ("PS3_HDD0_ROOT", "hdd0"),
            ("PS3_HDD1_ROOT", "hdd1"),
            ("PS3_DEV_FLASH", "flash"),
        ] {
            let value = command
                .get_envs()
                .find(|(name, _)| *name == variable)
                .and_then(|(_, value)| value);
            assert_eq!(value, Some(storage.join(folder).as_os_str()));
        }
    }
}
