//! Versioned, device-specific D3D12 library. Recipes and bytecode stay
//! independent of this file so a driver change can rebuild it locally.
#[allow(unsafe_code)]
mod bridge;

use std::{
    collections::hash_map::DefaultHasher,
    fs,
    hash::Hasher,
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

const MAGIC: &[u8; 8] = b"BANDPSO1";
const HEADER_BYTES: usize = 24;
const MAX_BYTES: usize = 128 * 1024 * 1024;

fn fingerprint(mut reader: impl Read) -> io::Result<u64> {
    let mut hasher = DefaultHasher::new();
    let mut buffer = vec![0; 256 * 1024];
    loop {
        let count = reader.read(&mut buffer)?;
        if count == 0 {
            return Ok(hasher.finish());
        }
        hasher.write(&buffer[..count]);
    }
}

pub(super) fn build_id() -> io::Result<u64> {
    static BUILD: std::sync::OnceLock<u64> = std::sync::OnceLock::new();
    if let Some(id) = BUILD.get() {
        return Ok(*id);
    }
    let id = fingerprint(fs::File::open(std::env::current_exe()?)?)?;
    Ok(*BUILD.get_or_init(|| id))
}

struct Archive {
    path: PathBuf,
    build: u64,
}

impl Archive {
    fn open(directory: &Path) -> io::Result<Self> {
        // A copied EXE has the same identity regardless of its path or mtime.
        let build = build_id()?;
        fs::create_dir_all(directory)?;
        Ok(Self {
            path: directory.join("driver-library.bin"),
            build,
        })
    }

    fn load(&self) -> io::Result<Vec<u8>> {
        let mut file = fs::File::open(&self.path)?;
        let mut header = [0; HEADER_BYTES];
        file.read_exact(&mut header)?;
        if &header[..8] != MAGIC || header[8..16] != self.build.to_le_bytes() {
            return Err(io::Error::other("port build changed"));
        }
        let mut bytes = Vec::new();
        let size = file.metadata()?.len().saturating_sub(HEADER_BYTES as u64);
        if size == 0 || size > MAX_BYTES as u64 {
            return Err(io::Error::other("invalid library size"));
        }
        bytes.reserve_exact(size as usize);
        file.take(size + 1).read_to_end(&mut bytes)?;
        if bytes.len() != size as usize
            || header[16..] != fingerprint(bytes.as_slice())?.to_le_bytes()
        {
            return Err(io::Error::other("incomplete or corrupt library"));
        }
        Ok(bytes)
    }

    fn save(&self, bytes: &[u8]) -> io::Result<()> {
        if bytes.is_empty() || bytes.len() > MAX_BYTES {
            return Err(io::Error::other("invalid library size"));
        }
        let temp = self
            .path
            .with_extension(format!("{}.tmp", std::process::id()));
        let mut file = fs::File::create(&temp)?;
        file.write_all(MAGIC)?;
        file.write_all(&self.build.to_le_bytes())?;
        file.write_all(&fingerprint(bytes)?.to_le_bytes())?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(temp, &self.path)
    }
}

#[cfg(test)]
mod tests;
