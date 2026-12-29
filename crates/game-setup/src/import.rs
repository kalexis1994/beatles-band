//! Publish only complete, verified assets. Profiles, caches and imported songs
//! are outside both the staging area and the list of installer-owned files.
use crate::disc::{self, Disc, ELF_NAME};
use std::{
    fs::{self, File},
    io,
    path::Path,
};

const MARKER: &str = ".the-beatle-band-disc";

pub fn install(
    root: &Path,
    mut disc: Disc,
    elf: &Path,
    owner: &str,
    mut progress: impl FnMut(usize) -> io::Result<()>,
) -> io::Result<()> {
    let expected = disc::executable(disc.edition);
    disc::verify_executable(disc.edition, elf)?;
    let local = root.join("local");
    let storage = local.join("bles00532");
    let destination = storage.join("disc");
    let executable = local.join(ELF_NAME);
    for dir in [root, &local, &storage] {
        if !dir.try_exists()? {
            fs::create_dir(dir)?;
        }
        check_directory(dir)?;
    }
    if destination.try_exists()? || executable.try_exists()? {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "Existing game files in the installation folder",
        ));
    }
    let stage = tempfile::Builder::new()
        .prefix("import-")
        .tempdir_in(root)?;
    let mut scratch = vec![0; 1024 * 1024];
    let staged_elf = stage.path().join(ELF_NAME);
    disc::transfer(
        expected,
        &mut File::open(elf)?,
        &mut File::create_new(&staged_elf)?,
        &mut scratch,
        &mut progress,
    )?;
    let staged_disc = stage.path().join("disc");
    for asset in std::mem::take(&mut disc.files) {
        let output = staged_disc.join(asset.path);
        fs::create_dir_all(
            output
                .parent()
                .ok_or_else(|| io::Error::other("Invalid destination"))?,
        )?;
        disc::transfer(
            asset,
            &mut disc.reader(asset)?,
            &mut File::create_new(output)?,
            &mut scratch,
            &mut progress,
        )?;
    }
    fs::write(staged_disc.join(MARKER), owner)?;
    fs::rename(&staged_disc, &destination)?;
    if let Err(error) = fs::rename(&staged_elf, executable) {
        fs::rename(&destination, &staged_disc)?;
        return Err(error);
    }
    Ok(())
}

fn check_directory(dir: &Path) -> io::Result<()> {
    let info = fs::symlink_metadata(dir)?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if info.file_attributes() & 0x400 != 0 {
            return Err(io::Error::other("Redirected install directory"));
        }
    }
    if !info.is_dir() {
        return Err(io::Error::other("Expected an installation directory"));
    }
    Ok(())
}

/// Rollback requires this transaction's owner token. Uninstall may follow
/// a major upgrade, so it accepts the previous product's ownership marker.
#[cfg(any(windows, test))]
pub(super) fn remove_import(root: &Path, owner: Option<&str>) -> io::Result<()> {
    let local = root.join("local");
    let storage = local.join("bles00532");
    let disc = storage.join("disc");
    for dir in [root, &local, &storage, &disc] {
        check_directory(dir)?;
    }
    let marker = disc.join(MARKER);
    let installed = fs::read_to_string(&marker)?;
    if installed.is_empty() || owner.is_some_and(|expected| expected != installed) {
        return Ok(());
    }
    let mut directories = std::collections::BTreeSet::new();
    // Both approved manifests have the same installation paths.
    for asset in disc::assets(crate::Edition::Europe)? {
        let file = disc.join(asset.path);
        for parent in file.ancestors().skip(1).take_while(|p| *p != disc) {
            if parent.try_exists()? {
                check_directory(parent)?;
            }
            directories.insert(parent.to_owned());
        }
        if file.try_exists()? {
            fs::remove_file(file)?;
        }
    }
    let elf = local.join(ELF_NAME);
    if elf.try_exists()? {
        fs::remove_file(elf)?;
    }
    fs::remove_file(marker)?;
    for dir in directories.iter().rev().chain([&disc, &storage, &local]) {
        // Leave directories containing saves or other user-created files.
        let _ = fs::remove_dir(dir);
    }
    let _ = fs::remove_dir(root);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rollback_checks_ownership_and_preserves_user_files() -> io::Result<()> {
        let root = tempfile::tempdir()?;
        let storage = root.path().join("local/bles00532");
        let disc = storage.join("disc");
        fs::create_dir_all(&disc)?;
        fs::write(disc.join(MARKER), "install-one")?;
        fs::write(disc.join("PS3_DISC.SFB"), "owned")?;
        fs::write(storage.join("profile.json"), "save")?;
        fs::write(disc.join("personal.txt"), "notes")?;
        remove_import(root.path(), Some("install-two"))?;
        assert!(disc.join("PS3_DISC.SFB").exists());
        remove_import(root.path(), Some("install-one"))?;
        assert!(!disc.join("PS3_DISC.SFB").exists());
        assert!(disc.join("personal.txt").exists());
        assert!(storage.join("profile.json").exists());
        Ok(())
    }
}
