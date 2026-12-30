use serde::{Deserialize, Serialize};
use std::{
    env, fs, io,
    path::{Path, PathBuf},
};

#[derive(Default, Serialize, Deserialize)]
pub(crate) struct Preferences {
    #[serde(default)]
    pub skip_intro: bool,
}

fn path() -> Option<PathBuf> {
    env::var_os("BAND_CONTROLS_FILE").map(|p| PathBuf::from(p).with_file_name("game.json"))
}

fn read(path: &Path) -> io::Result<Preferences> {
    let file = fs::File::open(path)?;
    if file.metadata()?.len() > 4096 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Oversized game settings",
        ));
    }
    Ok(serde_json::from_reader(file)?)
}

pub(super) fn load() -> Preferences {
    let Some(path) = path() else {
        return Preferences::default();
    };
    read(&path).unwrap_or_else(|error| {
        if error.kind() != io::ErrorKind::NotFound {
            eprintln!("[intro] Cannot read game settings: {error}");
        }
        Preferences::default()
    })
}

fn persist(path: &Path, skip_intro: bool) -> io::Result<()> {
    let directory = path
        .parent()
        .ok_or_else(|| io::Error::other("Missing settings directory"))?;
    let mut file = tempfile::NamedTempFile::new_in(directory)?;
    serde_json::to_writer_pretty(&mut file, &Preferences { skip_intro })?;
    file.as_file().sync_all()?;
    file.persist(path)?;
    Ok(())
}

pub(crate) fn save_changes() {
    let value = {
        let mut input = crate::state();
        if !std::mem::take(&mut input.intro.changed) {
            return;
        }
        input.intro.settings.skip_intro
    };
    if let Err(error) = path()
        .ok_or_else(|| io::Error::other("Missing game settings location"))
        .and_then(|path| persist(&path, value))
    {
        eprintln!("[intro] Cannot save game settings: {error}");
        let mut input = crate::state();
        input.intro.settings.skip_intro = !value;
        input.intro.save_failed = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preference_survives_relaunch_and_defaults_off() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let file = root.path().join("game.json");
        fs::write(&file, "{}")?;
        assert!(!read(&file)?.skip_intro);
        for value in [true, false] {
            persist(&file, value)?;
            assert_eq!(read(&file)?.skip_intro, value);
        }
        fs::write(&file, [0; 4097])?;
        assert!(read(&file).is_err());
        Ok(())
    }
}
