use super::{MSI_NAME, Release, manifest::MAX_PACKAGE};
use anyhow::{Result, ensure};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

fn transfer(mut input: impl Read, mut output: impl Write, limit: u64) -> Result<(u64, String)> {
    let mut hash = Sha256::new();
    let mut count = 0;
    let mut block = vec![0; 128 * 1024];
    loop {
        let n = input.read(&mut block)?;
        if n == 0 {
            break;
        }
        count += n as u64;
        ensure!(count <= limit, "Installer exceeds expected size");
        hash.update(&block[..n]);
        output.write_all(&block[..n])?;
    }
    Ok((count, format!("{:x}", hash.finalize())))
}
pub fn digest(reader: impl Read) -> Result<(u64, String)> {
    transfer(reader, std::io::sink(), MAX_PACKAGE)
}

/// Only a complete verified download is visible at the final MSI path.
pub fn stage(release: &Release, source: impl Read, cache: &Path) -> Result<PathBuf> {
    let dir = cache.join(release.version());
    fs::create_dir_all(&dir)?;
    let mut file = tempfile::NamedTempFile::new_in(&dir)?;
    let (size, hash) = transfer(source, &mut file, release.bytes)?;
    ensure!(
        size == release.bytes && hash == release.sha256,
        "Invalid update package"
    );
    file.as_file().sync_all()?;
    let destination = dir.join(MSI_NAME);
    file.persist(&destination)?;
    Ok(destination)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn failed_downloads_never_replace_a_verified_package() -> Result<()> {
        let cache = tempfile::tempdir()?;
        let (size, hash) = digest(&b"abc"[..])?;
        let release = Release::new("Test".into(), size, hash)?;
        let path = stage(&release, &b"abc"[..], cache.path())?;
        for invalid in ["", "ab", "abcd", "xyz"] {
            assert!(stage(&release, invalid.as_bytes(), cache.path()).is_err());
            assert_eq!(fs::read(&path)?, b"abc");
        }
        Ok(())
    }
}
