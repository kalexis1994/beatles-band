//! Folder selection is applied to the current MSI costing session. The
//! execute sequence also sets INSTALLROOT for unattended installs.
use super::{Session, run};
use std::{
    io,
    path::{Component, Path, Prefix},
};

#[unsafe(no_mangle)]
pub extern "system" fn ChooseFolder(handle: u32) -> u32 {
    run(handle, |s| {
        let current = s.get("INSTALLLOCATION")?;
        let mut dialog = rfd::FileDialog::new().set_title(s.get("BandDestination")?);
        if let Some(parent) = Path::new(&current).ancestors().find(|p| p.is_dir()) {
            dialog = dialog.set_directory(parent);
        }
        if let Some(path) = dialog.pick_folder() {
            s.set(
                "INSTALLLOCATION",
                path.to_str()
                    .ok_or_else(|| io::Error::other("Invalid folder name"))?,
            )?;
        }
        Ok(())
    })
}

fn valid(path: &Path, account: &Path) -> bool {
    let mut parts = path.components();
    if !matches!(parts.next(),Some(Component::Prefix(p)) if matches!(p.kind(),Prefix::Disk(_)))
        || !matches!(parts.next(), Some(Component::RootDir))
        || !matches!(parts.next(), Some(Component::Normal(_)))
        || !parts.all(|part| matches!(part, Component::Normal(_)))
    {
        return false;
    }
    let normalize = |path: &Path| Path::new(&path.to_string_lossy().to_lowercase()).to_owned();
    let install = normalize(path);
    let profile = normalize(account);
    !install.starts_with(&profile) && !profile.starts_with(&install)
}

fn check(s: &Session, path: &Path) -> io::Result<bool> {
    let profile = Path::new(&s.get("LocalAppDataFolder")?).join("The Beatle Band");
    if !valid(path, &profile)
        || path.join("local/bles00532/disc").try_exists()?
        || path.join("dist/TheBeatleBand.exe").try_exists()?
        || path.join("dist/The Beatles Rock Band.exe").try_exists()?
    {
        return Err(io::Error::other("Cannot install in this folder"));
    }
    let parent = path
        .ancestors()
        .find(|p| p.is_dir())
        .ok_or_else(|| io::Error::other("Drive unavailable"))?;
    if super::session::free_bytes(&parent.to_string_lossy())? < 5_000_000_000 {
        return Ok(false);
    }
    // Probe the nearest existing directory without leaving files behind.
    let probe = tempfile::tempdir_in(parent)?;
    probe.close()?;
    s.target("INSTALLROOT", &path.to_string_lossy())?;
    Ok(true)
}

#[unsafe(no_mangle)]
pub extern "system" fn CheckFolder(handle: u32) -> u32 {
    run(handle, |s| {
        let location = s.get("INSTALLLOCATION")?;
        let issue = match check(s, Path::new(&location)) {
            Ok(true) => String::new(),
            Ok(false) => s.get("BandSpace")?,
            Err(_) => s.get("BandInvalidFolder")?,
        };
        s.set("MediaIssue", &issue)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn must_select_a_local_subdirectory_separate_from_profile() {
        let profile = Path::new(r"C:\User\The Beatle Band");
        for path in [r"D:\My Games\The Beatle Band", r"C:\Games\The Beatle Band"] {
            assert!(valid(Path::new(path), profile));
        }
        for path in [
            r"C:\",
            r"relative",
            r"\\share\name\game",
            r"c:\user\the beatle band\Saves",
            r"C:\Games\..\App",
            r"C:\User",
        ] {
            assert!(!valid(Path::new(path), profile));
        }
    }
}
