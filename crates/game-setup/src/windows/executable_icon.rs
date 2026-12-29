//! Apply the user's disc artwork after InstallFiles and disc import. A repair
//! can leave a previously customized executable in place.
use super::icon_resources;
use crate::{
    disc_icon::{self, IconGroup},
    import::check_directory,
};
use sha2::{Digest, Sha256};
use std::{fs, io, path::Path};

pub(super) fn install(root: &Path) -> io::Result<()> {
    let digest = option_env!("BAND_SETUP_ENGINE_SHA256")
        .ok_or_else(|| io::Error::other("Missing packaged engine digest"))?;
    if !root.is_absolute() {
        return Err(io::Error::other(
            "Expected an absolute installation directory",
        ));
    }
    check_directory(root)?;
    let disc = root.join("local/bles00532/disc");
    let group = disc_icon::from_disc(&disc)?;
    apply(&root.join("dist"), &group, digest)
}

fn apply(directory: &Path, group: &IconGroup, engine_digest: &str) -> io::Result<()> {
    check_directory(directory)?;
    let game = directory.join("The Beatles Rock Band.exe");
    if !fs::symlink_metadata(&game)?.is_file() {
        return Err(io::Error::other("Expected the installed game executable"));
    }
    // Never modify the source executable or a different engine build. Keep
    // the installed file intact until Windows can read all new resources.
    let staged = tempfile::Builder::new()
        .suffix(".exe")
        .tempfile_in(directory)?
        .into_temp_path();
    fs::copy(&game, &staged)?;
    let mut hash = Sha256::new();
    io::copy(&mut fs::File::open(&staged)?, &mut hash)?;
    if !engine_digest.eq_ignore_ascii_case(&format!("{:x}", hash.finalize())) {
        if icon_resources::matches(&staged, group)? {
            return Ok(());
        }
        return Err(io::Error::other(
            "Unexpected executable during icon installation",
        ));
    }
    icon_resources::write(&staged, group)?;
    if !icon_resources::matches(&staged, group)? {
        return Err(io::Error::other("Cannot verify the installed game icon"));
    }
    staged.persist(&game).map_err(|error| error.error)?;
    icon_resources::notify_shell(&game);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn applies_only_to_the_packaged_engine_and_is_repeatable() -> io::Result<()> {
        let folder = tempfile::tempdir()?;
        let game = folder.path().join("The Beatles Rock Band.exe");
        fs::copy(std::env::current_exe()?, &game)?;
        let group = disc_icon::encode(&image::DynamicImage::new_rgba8(32, 16))?;
        let digest = || -> io::Result<String> {
            let mut hash = Sha256::new();
            io::copy(&mut fs::File::open(&game)?, &mut hash)?;
            Ok(format!("{:x}", hash.finalize()))
        };
        let original = digest()?;
        assert!(apply(folder.path(), &group, "wrong").is_err());
        assert_eq!(digest()?, original);
        apply(folder.path(), &group, &original)?;
        assert!(icon_resources::matches(&game, &group)?);
        let updated = digest()?;
        assert_ne!(original, updated);
        apply(folder.path(), &group, &original)?;
        assert_eq!(digest()?, updated);
        assert_eq!(folder.path().read_dir()?.count(), 1);
        Ok(())
    }
}
