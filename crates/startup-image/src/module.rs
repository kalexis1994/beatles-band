//! Each local build has an immutable directory. An atomic receipt selects
//! the active digest. This catches partial writes, not publisher identity.
use ps3_disc::Edition;
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    io,
    path::{Path, PathBuf},
};

pub const DIRECTORY: &str = "Modules/v1";
const RECEIPT: &str = "active.sha256";
pub const NAME: &str = "TheBeatleBand.Game.dll";

pub struct VerifiedModule {
    path: PathBuf,
    _file: File,
}

impl VerifiedModule {
    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// Accept only the account's fixed module location. Never load code from
/// installation media, a downloaded song or the current working directory.
pub fn verify(root: &Path) -> io::Result<VerifiedModule> {
    verify_cache(root.join(DIRECTORY))
}

/// Legacy developer builds carry both sets of startup resources.
pub fn verify_for(root: &Path, edition: Edition) -> io::Result<VerifiedModule> {
    let regional = root.join(DIRECTORY).join(edition.title_id());
    if regional.join(RECEIPT).try_exists()? {
        return verify_cache(regional);
    }
    verify(root)
}

fn verify_cache(cache: PathBuf) -> io::Result<VerifiedModule> {
    if !cache.is_absolute() {
        return Err(io::Error::other("Expected an absolute account directory"));
    }
    let receipt = cache.join(RECEIPT);
    if fs::metadata(&receipt)?.len() != 64 {
        return Err(io::Error::other("Invalid module receipt length"));
    }
    let expected = fs::read_to_string(receipt)?;
    if expected.len() != 64 || !expected.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(io::Error::other("Invalid module build digest"));
    }
    let path = cache.join(&expected).join(NAME);
    let mut options = File::options();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.share_mode(1);
    }
    let mut file = options.open(&path).map_err(|e| {
        io::Error::new(
            e.kind(),
            format!(
                "Prepare the local game module first. Missing or unreadable file: {}",
                path.display()
            ),
        )
    })?;
    if file.metadata()?.len() == 0 {
        return Err(io::Error::other("Empty game module"));
    }
    let mut hash = Sha256::new();
    io::copy(&mut file, &mut hash)?;
    if expected != format!("{:x}", hash.finalize()) {
        return Err(io::Error::other(
            "Local module does not match its build digest",
        ));
    }
    Ok(VerifiedModule { path, _file: file })
}

/// Publish a complete local compiler output. Previous builds remain readable
/// while a running process still has its module mapped.
pub fn publish(root: &Path, source: &mut impl io::Read) -> io::Result<VerifiedModule> {
    publish_to(root.join(DIRECTORY), source)
}

pub fn publish_for(
    root: &Path,
    edition: Edition,
    source: &mut impl io::Read,
) -> io::Result<VerifiedModule> {
    publish_to(root.join(DIRECTORY).join(edition.title_id()), source)
}

fn publish_to(cache: PathBuf, source: &mut impl io::Read) -> io::Result<VerifiedModule> {
    use io::{Seek, Write};
    if !cache.is_absolute() {
        return Err(io::Error::other("Expected an absolute account directory"));
    }
    fs::create_dir_all(&cache)?;
    let staging = tempfile::tempdir_in(&cache)?;
    let mut library = File::options()
        .read(true)
        .write(true)
        .create_new(true)
        .open(staging.path().join(NAME))?;
    if io::copy(source, &mut library)? == 0 {
        return Err(io::Error::other("Empty module build"));
    }
    library.sync_all()?;
    library.rewind()?;
    let mut hash = Sha256::new();
    io::copy(&mut library, &mut hash)?;
    drop(library);
    let digest = format!("{:x}", hash.finalize());
    let destination = cache.join(&digest);
    if !destination.try_exists()? {
        fs::rename(staging.path(), &destination)?;
    } else {
        let mut existing = File::open(destination.join(NAME))?;
        let mut check = Sha256::new();
        io::copy(&mut existing, &mut check)?;
        if digest != format!("{:x}", check.finalize()) {
            return Err(io::Error::other("Damaged local module cache"));
        }
    }
    let mut receipt = tempfile::NamedTempFile::new_in(&cache)?;
    receipt.write_all(digest.as_bytes())?;
    receipt.as_file().sync_all()?;
    receipt.persist(cache.join(RECEIPT)).map_err(|e| e.error)?;
    verify_cache(cache)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn regional_modules_do_not_replace_other_editions_or_the_developer_build() -> io::Result<()> {
        let home = tempfile::tempdir()?;
        let root = home.path();
        let eu = publish_for(root, Edition::Europe, &mut &b"EU"[..])?;
        assert!(verify_for(root, Edition::UnitedStates).is_err());
        let both = publish(root, &mut &b"developer"[..])?;
        assert_eq!(verify_for(root, Edition::UnitedStates)?.path(), both.path());
        let us = publish_for(root, Edition::UnitedStates, &mut &b"US"[..])?;
        assert_eq!(verify_for(root, Edition::UnitedStates)?.path(), us.path());
        assert_eq!(verify_for(root, Edition::Europe)?.path(), eu.path());
        assert_eq!(verify(root)?.path(), both.path());
        Ok(())
    }

    #[test]
    fn bad_or_missing_receipts_never_select_external_paths() -> io::Result<()> {
        let home = tempfile::tempdir()?;
        let cache = home.path().join(DIRECTORY);
        assert!(verify(home.path()).is_err());
        fs::create_dir_all(&cache)?;
        for value in ["".to_owned(), "../".repeat(21) + "x", "a".repeat(65)] {
            fs::write(cache.join(RECEIPT), value)?;
            assert!(verify(home.path()).is_err());
        }
        assert!(verify(Path::new("relative")).is_err());
        Ok(())
    }

    #[test]
    fn activation_is_atomic_reusable_and_detects_corruption() -> io::Result<()> {
        let home = tempfile::tempdir()?;
        let first = publish(home.path(), &mut &b"first"[..])?;
        assert_eq!(
            publish(home.path(), &mut &b"first"[..])?.path(),
            first.path()
        );
        assert!(publish(home.path(), &mut io::empty()).is_err());
        assert_eq!(verify(home.path())?.path(), first.path());
        let next = publish(home.path(), &mut &b"second"[..])?.path().to_owned();
        assert_ne!(next, first.path());
        assert!(first.path().is_file());
        fs::write(next, b"damage")?;
        assert!(verify(home.path()).is_err());
        Ok(())
    }
}
