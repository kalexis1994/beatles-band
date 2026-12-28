//! Locate embedded shader packages without extracting the disc or assuming
//! a particular ARK part number. Never retain a whole multi-gigabyte archive.
use super::package::SIGNATURE;
use memchr::memmem;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Read, Seek, SeekFrom},
    path::Path,
    time::SystemTime,
};

const CHUNK: usize = 2 * 1024 * 1024;
const MAX_PACKAGE: u64 = 64 * 1024 * 1024;
const MAX_CANDIDATES: usize = 32;

#[derive(Serialize, Deserialize, PartialEq, Eq)]
pub(super) struct Part {
    name: String,
    bytes: u64,
    modified: SystemTime,
}

pub(super) fn parts(root: &Path) -> io::Result<Vec<Part>> {
    let mut parts = Vec::new();
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        let path = entry.path();
        if !path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("ark"))
            || !entry.file_type()?.is_file()
        {
            continue;
        }
        let metadata = entry.metadata()?;
        parts.push(Part {
            name: entry
                .file_name()
                .into_string()
                .map_err(|_| io::Error::other("invalid ARK name"))?,
            bytes: metadata.len(),
            modified: metadata.modified()?,
        });
    }
    parts.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(parts)
}

pub(super) fn scan(
    root: &Path,
    parts: &[Part],
    mut progress: impl FnMut(usize),
) -> io::Result<Vec<Vec<u8>>> {
    let total = parts.iter().map(|p| p.bytes as u128).sum::<u128>().max(1);
    let mut consumed = 0u128;
    let mut candidates = Vec::new();
    let mut budget = MAX_PACKAGE * 2;
    for part in parts {
        let mut file = fs::File::open(root.join(&part.name))?;
        let offsets = offsets(&mut file, CHUNK, |bytes| {
            consumed += bytes as u128;
            progress((consumed * 100 / total) as usize);
        })?;
        for offset in offsets {
            let bytes = part.bytes.saturating_sub(offset).min(MAX_PACKAGE);
            if candidates.len() >= MAX_CANDIDATES || bytes > budget {
                return Err(io::Error::other("shader package scan limit exceeded"));
            }
            budget -= bytes;
            file.seek(SeekFrom::Start(offset))?;
            let mut payload = vec![0; bytes as usize];
            file.read_exact(&mut payload)?;
            candidates.push(payload);
        }
    }
    Ok(candidates)
}

pub(super) fn offsets(
    mut reader: impl Read,
    chunk: usize,
    mut progress: impl FnMut(usize),
) -> io::Result<Vec<u64>> {
    let mut buffer = vec![0; chunk + SIGNATURE.len() - 1];
    let finder = memmem::Finder::new(SIGNATURE);
    let mut found = Vec::new();
    let mut consumed = 0u64;
    let mut carry = 0;
    loop {
        let count = reader.read(&mut buffer[carry..carry + chunk])?;
        if count == 0 {
            return Ok(found);
        }
        let end = carry + count;
        for index in finder.find_iter(&buffer[..end]) {
            if found.len() >= MAX_CANDIDATES {
                return Err(io::Error::other("too many shader candidates"));
            }
            found.push(consumed - carry as u64 + index as u64);
        }
        consumed += count as u64;
        carry = end.min(SIGNATURE.len() - 1);
        buffer.copy_within(end - carry..end, 0);
        progress(count);
    }
}
