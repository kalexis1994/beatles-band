//! Only entries whose canonical filename matches the archive identity belong
//! to this library. Indexed entries never retain source paths from Downloads.
use super::{Problem, Song, archive};
use std::{
    fs::{self, File},
    io,
    path::Path,
    time::SystemTime,
};

#[derive(Debug, PartialEq, Eq)]
pub struct Entry {
    song: Song,
    modified: SystemTime,
    bytes: u64,
}

impl Song {
    pub(super) fn filename(&self) -> String {
        format!("{}-{}.zip", self.id, self.key)
    }
}

pub(super) fn lock(library: &Path) -> io::Result<File> {
    let file = File::options()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(library.join(".lock"))?;
    file.lock()?;
    Ok(file)
}

impl Entry {
    pub fn song(&self) -> &Song {
        &self.song
    }

    fn read(path: &Path) -> Result<Self, Problem> {
        let metadata = path.symlink_metadata()?;
        if !metadata.is_file() {
            return Err(Problem::InvalidArchive);
        }
        let song = archive::summary(File::open(path)?)?;
        if path.file_name() != Some(song.filename().as_ref()) {
            return Err(Problem::InvalidDescriptor);
        }
        Ok(Self {
            song,
            modified: metadata.modified()?,
            bytes: metadata.len(),
        })
    }

    /// Reject stale selections, links and replaced packages under the same
    /// lock used by imports. Only the managed copy can be removed.
    pub fn remove_from(&self, library: &Path) -> Result<(), Problem> {
        let _lock = lock(library)?;
        let path = library.join(self.song.filename());
        if Self::read(&path)? != *self {
            return Err(Problem::Storage(io::Error::other(
                "Song changed since selection",
            )));
        }
        fs::remove_file(path)?;
        Ok(())
    }
}

pub fn list(library: &Path) -> Result<Vec<Entry>, Problem> {
    let mut entries = Vec::new();
    if !library.try_exists()? {
        return Ok(entries);
    }
    for item in fs::read_dir(library)? {
        let item = item?;
        let path = item.path();
        if path.extension().is_none_or(|ext| ext != "zip") || !item.file_type()?.is_file() {
            continue;
        }
        match Entry::read(&path) {
            Ok(entry) => entries.push(entry),
            Err(error) => eprintln!("[songs] Skipping {} - {error:?}", path.display()),
        }
    }
    entries.sort_by_cached_key(|entry| (entry.song.title.to_lowercase(), entry.song.id));
    Ok(entries)
}
