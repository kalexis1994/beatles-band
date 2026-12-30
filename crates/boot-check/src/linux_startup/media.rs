//! Select a disc once and keep its verified assets outside the application.
mod picker;

use game_setup::{Disc, DiscMessages, install};
use std::{
    ffi::OsString,
    fs, io,
    path::{Path, PathBuf},
};

#[derive(Debug, PartialEq)]
pub(super) enum Launch {
    Native,
    Import(PathBuf),
    Proton,
}

impl Launch {
    pub(super) fn parse(mut args: impl Iterator<Item = OsString>) -> io::Result<Self> {
        match (args.next(), args.next(), args.next()) {
            (None, None, None) => Ok(Self::Native),
            (Some(flag), None, None) if flag == "--proton" => Ok(Self::Proton),
            (Some(flag), Some(path), None) if flag == "--iso" && !path.is_empty() => {
                Ok(Self::Import(path.into()))
            }
            _ => Err(io::Error::other(
                "Usage: the-beatle-band-launcher [--iso PATH | --proton]",
            )),
        }
    }

    pub(super) fn resolve(
        self,
        installation: &Path,
        account: &Path,
    ) -> io::Result<Option<PathBuf>> {
        self.resolve_with(installation, account, |media| {
            let labels = picker::messages()?;
            let Some(path) = picker::choose(&labels)? else {
                return Ok(false);
            };
            match import(media, &path, Some(&labels)) {
                Ok(()) => Ok(true),
                Err(error) if error.kind() == io::ErrorKind::Interrupted => Ok(false),
                Err(error) => {
                    let message = if error.kind() == io::ErrorKind::InvalidData {
                        &labels.invalid
                    } else {
                        &labels.failure
                    };
                    picker::show_error(message);
                    Err(error)
                }
            }
        })
    }

    fn resolve_with(
        self,
        installation: &Path,
        account: &Path,
        interactive_import: impl FnOnce(&Path) -> io::Result<bool>,
    ) -> io::Result<Option<PathBuf>> {
        // Wine configures its own VFS relative to the Windows executable.
        let explicit = match self {
            Self::Proton => return Ok(Some(installation.to_owned())),
            Self::Native => None,
            Self::Import(path) => Some(path),
        };
        let media = account.join("Media");
        for root in [media.as_path(), installation] {
            if root.join("local/bles00532/disc").try_exists()? {
                if explicit.is_some() {
                    return Err(io::Error::new(
                        io::ErrorKind::AlreadyExists,
                        format!("Game files already installed under {}", root.display()),
                    ));
                }
                return Ok(Some(root.to_owned()));
            }
        }
        if let Some(path) = explicit {
            import(&media, &path, None)?;
        } else if !interactive_import(&media)? {
            return Ok(None);
        }
        Ok(Some(media))
    }
}

fn import(media: &Path, selected: &Path, labels: Option<&DiscMessages>) -> io::Result<()> {
    let disc =
        Disc::open(selected).map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    let edition = disc.edition.title_id();
    fs::create_dir_all(media)?;
    let mut progress = picker::Progress::new(disc.install_size_bytes(), edition, labels);
    install(media, disc, "linux", |bytes| progress.advance(bytes))?;
    progress.finish();
    eprintln!("[setup] Installed {edition} in {}", media.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_paths_and_rejects_ambiguous_arguments() -> io::Result<()> {
        let parse = |args: &[&str]| Launch::parse(args.iter().map(OsString::from));
        assert_eq!(
            parse(&["--iso", "My game.iso"])?,
            Launch::Import("My game.iso".into())
        );
        assert_eq!(parse(&["--proton"])?, Launch::Proton);
        assert!(parse(&["--iso"]).is_err());
        assert!(parse(&["--proton", "--iso", "game.iso"]).is_err());
        Ok(())
    }

    #[test]
    fn cancellation_and_invalid_media_leave_no_install() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let account = temp.path().join("account");
        assert_eq!(
            Launch::Native.resolve_with(temp.path(), &account, |_| Ok(false))?,
            None
        );
        let bad = temp.path().join("invalid.iso");
        fs::write(&bad, b"invalid")?;
        assert!(Launch::Import(bad).resolve(temp.path(), &account).is_err());
        assert!(!account.exists());
        Ok(())
    }

    #[test]
    fn resumes_legacy_and_managed_installs_without_prompting_or_overwriting() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let account = temp.path().join("account");
        for root in [temp.path().to_owned(), account.join("Media")] {
            fs::create_dir_all(root.join("local/bles00532/disc"))?;
            let resolved = Launch::Native.resolve_with(temp.path(), &account, |_| {
                Err(io::Error::other("Unexpected file picker"))
            })?;
            assert_eq!(resolved, Some(root));
            let conflict = Launch::Import("other.iso".into()).resolve(temp.path(), &account);
            assert!(matches!(conflict, Err(error) if error.kind() == io::ErrorKind::AlreadyExists));
        }
        Ok(())
    }
}
