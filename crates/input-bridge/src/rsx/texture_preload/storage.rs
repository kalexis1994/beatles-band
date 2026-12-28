//! Three rotating files keep recent bursts local. Only the worker writes to
//! disk. A partial write never replaces the previous completed batch.
use super::{Batch, Key, MAX_BATCH_BYTES, MAX_ENTRIES, content_hash};
use crate::{performance::Song, rsx::song_preload};
use std::{
    fs,
    io::{self, BufReader, BufWriter, Read, Write},
    path::{Path, PathBuf},
};

const MAGIC: &[u8; 4] = b"BTX1";

fn slots(directory: &Path) -> [PathBuf; 3] {
    let mut files = ["0.bin", "1.bin", "2.bin"].map(|name| directory.join(name));
    files.sort_by_cached_key(|path| {
        std::cmp::Reverse(fs::metadata(path).and_then(|m| m.modified()).ok())
    });
    files
}

// Preserve the BTX1 checksum on disk. Only the cache reader and writer
// need its serial multiplication loop. BC blocks contain whole u64 words.
fn disk_checksum(bytes: &[u8]) -> u64 {
    bytes
        .as_chunks::<8>()
        .0
        .iter()
        .fold(1469598103934665603, |hash, word| {
            (hash ^ u64::from_le_bytes(*word)).wrapping_mul(1099511628211)
        })
}

fn word(reader: &mut impl Read) -> io::Result<u32> {
    let mut bytes = [0; 4];
    reader.read_exact(&mut bytes)?;
    Ok(u32::from_le_bytes(bytes))
}

fn read_batch(mut reader: impl Read) -> io::Result<Batch> {
    let mut magic = [0; 4];
    reader.read_exact(&mut magic)?;
    let count = word(&mut reader)? as usize;
    if magic != *MAGIC || count > MAX_ENTRIES {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut batch = Batch::default();
    for _ in 0..count {
        let mut key = Key {
            format: word(&mut reader)?,
            width: word(&mut reader)?,
            height: word(&mut reader)?,
            mip_count: word(&mut reader)?,
            content_hash: u64::from(word(&mut reader)?) | (u64::from(word(&mut reader)?) << 32),
        };
        let layout = key.layout().ok_or(io::ErrorKind::InvalidData)?;
        if layout.source_bytes > MAX_BATCH_BYTES - batch.bytes {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let mut source = vec![0; layout.source_bytes];
        reader.read_exact(&mut source)?;
        if disk_checksum(&source) != key.content_hash {
            return Err(io::ErrorKind::InvalidData.into());
        }
        key.content_hash = content_hash(&source);
        batch.bytes += source.len();
        if batch.images.insert(key, source).is_some() {
            return Err(io::ErrorKind::InvalidData.into());
        }
    }
    Ok(batch)
}

pub(super) fn visit(directory: &Path, mut visit: impl FnMut(Key, Vec<u8>)) {
    for path in slots(directory) {
        let Ok(file) = fs::File::open(&path) else {
            continue;
        };
        match read_batch(BufReader::new(file)) {
            Ok(batch) => {
                for (key, source) in batch.images {
                    visit(key, source);
                }
            }
            Err(error) => eprintln!("[textures] Ignoring {}: {error}", path.display()),
        }
    }
}

fn write_batch(mut writer: impl Write, batch: &Batch) -> io::Result<()> {
    writer.write_all(MAGIC)?;
    writer.write_all(&(batch.images.len() as u32).to_le_bytes())?;
    for (key, source) in &batch.images {
        for value in [key.format, key.width, key.height, key.mip_count] {
            writer.write_all(&value.to_le_bytes())?;
        }
        if content_hash(source) != key.content_hash {
            return Err(io::ErrorKind::InvalidData.into());
        }
        writer.write_all(&disk_checksum(source).to_le_bytes())?;
        writer.write_all(source)?;
    }
    writer.flush()
}

fn save(directory: &Path, batch: &Batch) -> io::Result<()> {
    let path = &slots(directory)[2];
    let temporary = directory.join(format!("{}.tmp", std::process::id()));
    write_batch(BufWriter::new(fs::File::create(&temporary)?), batch)?;
    fs::rename(temporary, path)
}

pub(super) fn song_batch(directory: &Path) -> Option<Batch> {
    let file = fs::File::open(directory.join("materials.bin")).ok()?;
    read_batch(BufReader::new(file)).ok()
}

// Merge smaller scene changes on the writer thread. A later visit can add
// effects without rotating out the stage's opening materials.
fn save_materials(directory: &Path, batch: &Batch) -> io::Result<()> {
    fs::create_dir_all(directory)?;
    let mut merged = song_batch(directory).unwrap_or_default();
    let initial = merged.images.len();
    for (&key, bytes) in &batch.images {
        merged.record(key, bytes);
    }
    if merged.images.len() == initial {
        return Ok(());
    }
    let temporary = directory.join(format!("{}.tmp", std::process::id()));
    write_batch(BufWriter::new(fs::File::create(&temporary)?), &merged)?;
    fs::rename(temporary, directory.join("materials.bin"))
}

pub(super) type Writer = super::super::cache_writer::CacheWriter<(Option<Song>, Batch)>;

pub(super) fn start_writer(directory: PathBuf) -> io::Result<Writer> {
    fs::create_dir_all(&directory)?;
    Writer::start("texture-cache", 2, move |(song, entry)| match song {
        Some(song) => save_materials(&song_preload::directory(&directory, *song), entry),
        None => save(&directory, entry),
    })
}

#[cfg(test)]
mod tests;
