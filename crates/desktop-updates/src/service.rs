//! Run exclusively on a worker. A check never downloads the installer.
use crate::{MSI_NAME, Offer, Release, digest, offers, transport};
use anyhow::{Context, Result, ensure};
use std::{
    env,
    fs::File,
    io::{Read, Write},
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

pub fn cache() -> Result<PathBuf> {
    env::var_os("BAND_UPDATE_DIR")
        .map(PathBuf::from)
        .map(|path| installer_path(&path))
        .filter(|path| path.is_absolute())
        .context("Missing update directory")
}

// Windows file I/O accepts mixed separators but msiexec reports error 1619.
fn installer_path(path: &Path) -> PathBuf {
    path.components().collect()
}

pub fn installed_game() -> Result<PathBuf> {
    let path = windows_registry::CURRENT_USER
        .open(r"Software\The Beatle Band")?
        .get_string("InstallPath")?;
    let game = PathBuf::from(path).join("dist/The Beatles Rock Band.exe");
    ensure!(
        game.is_absolute() && game.is_file(),
        "Missing installed game"
    );
    Ok(game)
}

fn helper() -> Result<PathBuf> {
    let game = installed_game()?;
    ensure!(
        game.canonicalize()? == env::current_exe()?.canonicalize()?,
        "Not the installed game"
    );
    let helper = game.with_file_name("TheBeatleBandUpdate.exe");
    ensure!(helper.is_file(), "Missing update helper");
    Ok(helper)
}

/// Keep this handle alive through msiexec so the verified bytes cannot be
/// replaced or opened for writing between verification and installation.
pub fn package(cache: &Path, release: &Release) -> Result<(PathBuf, File)> {
    let path = cache.join(release.version()).join(MSI_NAME);
    let file = File::options().read(true).share_mode(1).open(&path)?;
    let (size, hash) = digest(&file)?;
    ensure!(
        size == release.bytes && hash == release.sha256,
        "Invalid installer"
    );
    Ok((path, file))
}

fn describe(release: &Release, ready: bool) -> Offer {
    Offer {
        version: release.version().into(),
        bytes: release.bytes,
        ready,
        installed: helper().is_ok(),
    }
}

/// The menu owns scheduling. A request always queries the current release,
/// even when a previous session checked recently.
pub fn check() -> Result<Option<Offer>> {
    let root = cache()?;
    let release = match offers::refresh(&root, transport::metadata) {
        Ok(result) => result,
        Err(error) => {
            // A verified download can still be applied while offline.
            let Some(release) = offers::pending(&root)? else {
                return Err(error);
            };
            package(&root, &release)?;
            return Ok(Some(describe(&release, true)));
        }
    };
    Ok(release.map(|release| describe(&release, package(&root, &release).is_ok())))
}

pub fn expected(cache: &Path, version: &str) -> Result<Release> {
    let release = offers::pending(cache)?.context("No pending update")?;
    ensure!(release.version() == version, "The offered version changed");
    Ok(release)
}

pub fn download(version: &str) -> Result<Offer> {
    helper()?;
    let root = cache()?;
    let release = expected(&root, version)?;
    transport::download(&root, &release)?;
    Ok(describe(&release, true))
}

/// The MSI replaces both installed executables. The waiting helper must
/// run outside their directory and acknowledge readiness before game exit.
pub fn handoff(version: &str) -> Result<()> {
    let cache = cache()?;
    let release = expected(&cache, version)?;
    let dir = cache.join(release.version());
    let mut file = tempfile::NamedTempFile::new_in(&dir)?;
    std::io::copy(&mut File::open(helper()?)?, &mut file)?;
    file.flush()?;
    let path = dir.join("ApplyUpdate.exe");
    drop(file.persist(&path)?);
    let mut child = Command::new(path)
        .current_dir(dir)
        .arg("--apply")
        .arg(version)
        .arg(std::process::id().to_string())
        // Only the readiness pipe should survive the game process.
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut signal = [0; 1];
    child
        .stdout
        .take()
        .context("No helper pipe")?
        .read_exact(&mut signal)?;
    ensure!(
        signal == [1],
        "Update helper could not prepare the installation"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn installer_gets_native_separators_including_in_the_storage_root() {
        let mixed = Path::new(r"C:\User Data/Cache/Updates")
            .join("0.2.0")
            .join(MSI_NAME);
        assert_eq!(
            installer_path(&mixed).as_os_str(),
            r"C:\User Data\Cache\Updates\0.2.0\TheBeatleBand.msi"
        );
    }
}
