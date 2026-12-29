//! Writable data belongs to the OS account and is shared by both disc regions.
use std::{
    env, fs, io,
    path::{Path, PathBuf},
};

fn account_directory() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        env::var_os("LOCALAPPDATA").map(|base| PathBuf::from(base).join("The Beatle Band"))
    }
    #[cfg(not(windows))]
    {
        env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|base| base.is_absolute())
            .or_else(|| env::home_dir().map(|base| base.join(".local/share")))
            .map(|base| base.join("the-beatle-band"))
    }
}

pub(crate) fn root() -> io::Result<PathBuf> {
    env::var_os("BAND_USER_ROOT")
        .map(PathBuf::from)
        .or_else(account_directory)
        .filter(|base| base.is_absolute())
        .ok_or_else(|| io::Error::other("Cannot locate an absolute user data directory"))
}

pub(crate) fn prepare(media: &Path) -> io::Result<PathBuf> {
    let root = root()?;
    initialize(media, &root).map_err(|error| {
        io::Error::new(
            error.kind(),
            format!(
                "Cannot prepare {}. Original files remain in {}. {error}",
                root.display(),
                media.display()
            ),
        )
    })?;
    Ok(root)
}

pub(super) fn initialize(media: &Path, root: &Path) -> io::Result<()> {
    for directory in [
        "Config",
        "Profiles",
        "Songs",
        "Saves/dev_hdd0/game",
        "Saves/dev_hdd0/home/00000001/savedata",
        "Saves/trophies",
        "Cache/hdd1/cache",
        "Cache/glyphs",
        "Cache/runs",
    ] {
        fs::create_dir_all(root.join(directory))?;
    }
    crate::legacy_import::migrate(media, root)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_start_does_not_write_to_the_installation() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let media = temp.path().join("read only");
        let root = temp.path().join("User Data");
        initialize(&media, &root)?;
        assert!(!media.exists());
        for folder in ["Config", "Profiles", "Songs", "Saves", "Cache"] {
            assert!(root.join(folder).is_dir());
        }
        Ok(())
    }
}
