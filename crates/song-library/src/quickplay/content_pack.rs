//! Map known public package metadata to the title's installation layout.
//! Routing is independent of authorization. The game opens the original
//! container through its normal reader when it loads a native pack.
use crate::Problem;
use std::{fs, io::Read, path::Path};

pub(super) const GENERIC: &str = "band_imports";
pub(super) const CUSTOM: &str = "CCF0001";

/// The pack folder is not the suffix of the content ID. Never use a string
/// from a downloaded archive as an installation directory.
pub(super) fn uses_native_layout(path: &Path) -> Result<bool, Problem> {
    let mut file = fs::File::open(path)?;
    let mut header = [0; 144];
    file.read_exact(&mut header)?;
    let content = header[16..64].split(|&b| b == 0).next();
    if content != Some(b"UP0006-BLUS30282_00-RBBRBCDLCCCF0002".as_slice()) {
        return Ok(false);
    }
    // Only the observed v2 fixed-block layout is supported. Check the
    // declared extent before handing this package to the native loader.
    if header[4..12] != [0, 0, 0, 2, 0, 0, 0, 3] || header[128..136] != [0, 0, 0, 12, 0, 0, 64, 0] {
        return Err(Problem::InvalidAssets);
    }
    let size = u64::from_be_bytes(
        header[136..144]
            .try_into()
            .map_err(|_| Problem::InvalidAssets)?,
    );
    let available = file.metadata()?.len().saturating_sub(256);
    if size < 14
        || size > available
        || size.next_multiple_of(16) + 16 * size.div_ceil(16384) > available
    {
        return Err(Problem::InvalidAssets);
    }
    Ok(true)
}

#[derive(Default)]
pub(super) struct Snapshot {
    records: String,
    pub members: Vec<(u32, String)>,
}

impl Snapshot {
    pub fn append(
        &mut self,
        directory: &Path,
        pack: &Path,
        song: &crate::Song,
        record: &str,
    ) -> Result<(), Problem> {
        let songs = pack.join("songs");
        fs::create_dir_all(&songs)?;
        fs::rename(directory, songs.join(&song.key))?;
        self.records.push_str(record);
        self.members.push((song.id, song.key.clone()));
        Ok(())
    }

    pub fn finish(&self, root: &Path, staging: &Path, name: &str) -> Result<(), Problem> {
        if self.members.is_empty() {
            return super::replace(root, name, None);
        }
        let directory = staging.join(name);
        fs::write(directory.join("songs/songs.dta"), &self.records)?;
        super::ownership::mark(&directory, name)?;
        super::replace(root, name, Some(&directory))
    }
}
