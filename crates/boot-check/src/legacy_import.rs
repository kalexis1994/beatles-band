//! One-time copy from the pre-0.2 launch layout. A retry after an interruption
//! can only fill missing entries. Keep original saves intact for recovery.
use std::{
    fs::{self, File},
    io::{self, Write},
    path::Path,
};
use tempfile::NamedTempFile;

const COMPLETE: &str = ".legacy-import-v1";
const SAVE_DIRECTORY: &str = "dev_hdd0/home/00000001/savedata";

pub(super) fn migrate(legacy: &Path, root: &Path) -> io::Result<()> {
    if root.join(COMPLETE).try_exists()? || !legacy.try_exists()? {
        return Ok(());
    }
    let lock = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(root.join(".migration.lock"))?;
    lock.lock()?;
    if root.join(COMPLETE).try_exists()? {
        return Ok(());
    }
    let mut found = false;
    for name in [
        "controls.json",
        "display.json",
        "performance.json",
        "audio.json",
        "profile.json",
    ] {
        let source = legacy.join(name);
        if source.try_exists()? {
            let folder = if name == "profile.json" {
                "Profiles"
            } else {
                "Config"
            };
            copy_file(&source, &root.join(folder).join(name))?;
            found = true;
        }
    }
    found |= copy_matching(&legacy.join("songs"), &root.join("Songs"), "zip")?;
    let saves = root.join("Saves");
    let target = saves.join(SAVE_DIRECTORY);
    // Native Vulkan and desktop/Proton used different working directories.
    let sessions = if cfg!(windows) {
        ["play", "vulkan"]
    } else {
        ["vulkan", "play"]
    };
    for session in sessions {
        let game = legacy.join(session).join("gamedata");
        found |= copy_slots(&game.join(SAVE_DIRECTORY), &target)?;
        found |= copy_matching(&game.join("trophies"), &saves.join("trophies"), "json")?;
    }
    found |= copy_slots(&legacy.join("hdd0/home/00000001/savedata"), &target)?;
    if found {
        File::create_new(root.join(COMPLETE))?.sync_all()?;
    }
    Ok(())
}

fn copy_matching(source: &Path, target: &Path, extension: &str) -> io::Result<bool> {
    if !source.try_exists()? {
        return Ok(false);
    }
    let mut found = false;
    for item in fs::read_dir(source)? {
        let item = item?;
        if item
            .path()
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case(extension))
        {
            copy_file(&item.path(), &target.join(item.file_name()))?;
            found = true;
        }
    }
    Ok(found)
}

fn copy_file(source: &Path, target: &Path) -> io::Result<()> {
    if target.try_exists()? {
        return if target.is_file() {
            Ok(())
        } else {
            Err(io::Error::other(format!(
                "Expected a file at {}",
                target.display()
            )))
        };
    }
    if !source.symlink_metadata()?.is_file() {
        return Err(io::Error::other(format!(
            "Expected a regular file at {}",
            source.display()
        )));
    }
    let mut input = File::open(source)?;
    let mut stage = NamedTempFile::new_in(
        target
            .parent()
            .ok_or_else(|| io::Error::other("Missing destination"))?,
    )?;
    let size = input.metadata()?.len();
    if io::copy(&mut input, &mut stage)? != size {
        return Err(io::Error::other(format!(
            "File changed during import: {}",
            source.display()
        )));
    }
    stage.flush()?;
    stage.as_file().sync_all()?;
    stage
        .persist_noclobber(target)
        .map_err(|error| error.error)?;
    Ok(())
}

/// Publish each PS3 slot as a unit so a save and its metadata always agree.
fn copy_slots(source: &Path, target: &Path) -> io::Result<bool> {
    if !source.try_exists()? {
        return Ok(false);
    }
    let mut found = false;
    for item in fs::read_dir(source)? {
        let item = item?;
        let name = item.file_name();
        let Some(name) = name.to_str() else { continue };
        if !["BLES00532-", "BLUS30282-"]
            .iter()
            .any(|prefix| name.starts_with(prefix))
        {
            continue;
        }
        let destination = target.join(name);
        if !item.file_type()?.is_dir() || !item.path().join("TBRB.SAV").is_file() {
            continue;
        }
        found = true;
        if destination.try_exists()? {
            if !destination.join("TBRB.SAV").is_file() {
                return Err(io::Error::other(format!(
                    "Incomplete save at {}",
                    destination.display()
                )));
            }
            continue;
        }
        let stage = tempfile::Builder::new()
            .prefix(".import-")
            .tempdir_in(target)?;
        for file in fs::read_dir(item.path())? {
            let file = file?;
            copy_file(&file.path(), &stage.path().join(file.file_name()))?;
        }
        fs::rename(stage.path(), destination)?;
    }
    Ok(found)
}

#[cfg(test)]
#[path = "legacy_import_tests.rs"]
mod tests;
