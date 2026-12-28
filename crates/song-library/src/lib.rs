//! Local library of validated single-song archives.
//! The bytes previewed are exactly the bytes committed. Only generated literal metadata reaches the guest.
mod archive;
mod catalog;
mod cover;
pub mod quickplay;
pub use catalog::{Entry, list};
pub use cover::Cover;
mod descriptor;

use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::Path,
};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ranks {
    pub guitar: Option<u16>,
    pub bass: Option<u16>,
    pub drums: Option<u16>,
    pub vocals: Option<u16>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Song {
    pub id: u32,
    pub key: String,
    pub title: String,
    /// Title identifier declared by the chart package. Diagnostic only.
    pub chart_title_id: Option<String>,
    pub album: String,
    pub year: Option<u16>,
    pub vocal_parts: Option<u8>,
    pub duration_ms: Option<u32>,
    pub ranks: Ranks,
    pub cover: Option<Cover>,
}

#[derive(Debug)]
pub enum Problem {
    InvalidArchive,
    InvalidDescriptor,
    InvalidAssets,
    TooLarge,
    Storage(io::Error),
}

impl From<zip::result::ZipError> for Problem {
    fn from(_: zip::result::ZipError) -> Self {
        Self::InvalidArchive
    }
}

impl From<io::Error> for Problem {
    fn from(error: io::Error) -> Self {
        Self::Storage(error)
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Added,
    Duplicate,
}

pub struct Candidate {
    song: Song,
    bytes: Vec<u8>,
}

impl Candidate {
    pub fn open(path: &Path) -> Result<Self, Problem> {
        Self::from_bytes(Self::read_archive(path)?)
    }

    fn read_archive(path: &Path) -> Result<Vec<u8>, Problem> {
        let file = File::open(path)?;
        let info = file.metadata()?;
        if !info.is_file() {
            return Err(Problem::InvalidArchive);
        }
        if info.len() > archive::LIMIT {
            return Err(Problem::TooLarge);
        }
        let mut bytes = Vec::new();
        file.take(archive::LIMIT + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 > archive::LIMIT {
            return Err(Problem::TooLarge);
        }
        Ok(bytes)
    }

    fn from_bytes(bytes: Vec<u8>) -> Result<Self, Problem> {
        Ok(Self {
            song: archive::inspect(&bytes)?,
            bytes,
        })
    }

    pub fn song(&self) -> &Song {
        &self.song
    }

    /// Library filenames are the index. Both the numeric ID and short name
    /// must be unique, regardless of the original archive name or revision.
    pub fn exists(&self, library: &Path) -> Result<bool, Problem> {
        if !library.try_exists()? {
            return Ok(false);
        }
        for entry in fs::read_dir(library)? {
            let name = entry?.file_name().to_string_lossy().to_ascii_lowercase();
            if let Some((id, key)) = name.strip_suffix(".zip").and_then(|s| s.split_once('-'))
                && (id.parse() == Ok(self.song.id) || key == self.song.key)
            {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Serialize the second duplicate check with publication across game instances.
    pub fn add_to(self, library: &Path) -> Result<Outcome, Problem> {
        fs::create_dir_all(library)?;
        let _lock = catalog::lock(library)?;
        if self.exists(library)? {
            return Ok(Outcome::Duplicate);
        }
        let mut staged = tempfile::NamedTempFile::new_in(library)?;
        staged.write_all(&self.bytes)?;
        staged.as_file().sync_all()?;
        let name = self.song.filename();
        staged
            .persist_noclobber(library.join(name))
            .map_err(|e| e.error)?;
        Ok(Outcome::Added)
    }
}
