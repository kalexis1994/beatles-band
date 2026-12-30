//! Both UI and silent installs validate the disc. A bundled build skips
//! account and ELF discovery and checks the installed DLL after file copy.
use super::{Session, run};
use crate::{Disc, Edition};
use game_module_builder::Stage;
use startup_image::{executable, module};
use std::{
    io,
    path::{Path, PathBuf},
};

fn account(s: &Session) -> io::Result<PathBuf> {
    let root = PathBuf::from(s.get("LocalAppDataFolder")?);
    if !root.is_absolute() {
        return Err(io::Error::other("Missing account folder"));
    }
    Ok(root.join("The Beatle Band"))
}

fn adjacent_input(source: &Path, edition: Edition) -> Option<PathBuf> {
    let folder = if source.is_dir() {
        source
    } else if source.file_name()?.eq_ignore_ascii_case("PARAM.SFO") {
        source.parent()?.parent()?
    } else {
        source.parent()?
    };
    [
        format!("{}.ELF", edition.title_id()),
        "EBOOT.ELF".to_owned(),
    ]
    .into_iter()
    .map(|name| folder.join(name))
    .find(|path| path.is_file())
}

/// The 0.2.0 installer stored the verified ELF beside the edition folder.
/// Never search beyond the selected media folder during a fresh install.
fn upgrade_input(root: &Path, edition: Edition) -> Option<PathBuf> {
    let local = root.join("local");
    adjacent_input(&local.join("bles00532/disc"), edition)
        .or_else(|| Some(local.join("EBOOT.ELF")).filter(|path| path.is_file()))
}

fn plan(s: &Session, edition: Edition, candidate: Option<PathBuf>) -> io::Result<Option<PathBuf>> {
    if module::verify_for(&account(s)?, edition).is_ok() {
        return Ok(None);
    }
    let explicit = s.get("MODULESOURCE")?;
    let input = if explicit.is_empty() {
        candidate
    } else {
        Some(PathBuf::from(explicit))
    };
    let Some(input) = input.filter(|path| path.is_absolute()) else {
        return Err(io::Error::other(s.get("BandMissingModule")?));
    };
    if executable::read_verified(&input, edition).is_err() {
        return Err(io::Error::other(s.get("BandWrongInput")?));
    }
    if game_module_builder::check_tools().is_err() {
        return Err(io::Error::other(s.get("BandBuildTools")?));
    }
    Ok(Some(input))
}

#[unsafe(no_mangle)]
pub extern "system" fn InspectLocalModule(handle: u32) -> u32 {
    run(handle, |s| {
        let key = if module::packaged_digest().is_some() {
            "BandModuleIncluded"
        } else if module::verify(&account(s)?).is_ok() {
            "BandModuleReady"
        } else {
            "BandBuildHint"
        };
        s.set("ModuleStatus", &s.get(key)?)
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn CheckMedia(handle: u32) -> u32 {
    run(handle, |s| {
        s.set("TitleId", "")?;
        let source = PathBuf::from(s.get("DISCIMAGE")?);
        let Ok(disc) = Disc::open(&source) else {
            return s.set("MediaIssue", &s.get("BandWrongDisc")?);
        };
        let message = if module::packaged_digest().is_some() {
            "BandModuleIncluded"
        } else {
            match plan(s, disc.edition, adjacent_input(&source, disc.edition)) {
                Ok(None) => "BandModuleReady",
                Ok(Some(_)) => "BandBuildPending",
                Err(error) => return s.set("MediaIssue", &error.to_string()),
            }
        };
        s.set("ModuleStatus", &s.get(message)?)?;
        s.set("TitleId", disc.edition.title_id())?;
        s.set("MediaIssue", "")
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn CheckLocalModule(handle: u32) -> u32 {
    run(handle, |s| {
        s.set("ModuleInputPath", "")?;
        let upgrade = !s.get("WIX_UPGRADE_DETECTED")?.is_empty();
        let (source, edition) = if !upgrade {
            let source = PathBuf::from(s.get("DISCIMAGE")?);
            let disc = Disc::open(&source)?;
            (source, disc.edition)
        } else {
            let root = PathBuf::from(s.get("INSTALLROOT")?);
            let disc = root.join("local/bles00532/disc");
            let edition = Edition::mounted(&disc)?;
            (root, edition)
        };
        if module::packaged_digest().is_some() {
            return Ok(());
        }
        let candidate = if upgrade {
            upgrade_input(&source, edition)
        } else {
            adjacent_input(&source, edition)
        };
        if let Some(path) = plan(s, edition, candidate)? {
            s.set(
                "ModuleInputPath",
                path.to_str()
                    .ok_or_else(|| io::Error::other("Invalid input path"))?,
            )?;
        }
        Ok(())
    })
}

pub(super) fn verify_installed(root: &Path) -> io::Result<()> {
    if let Some(digest) = module::packaged_digest() {
        let directory = root.join("dist");
        crate::import::check_directory(&directory)?;
        module::verify_packaged(&directory, digest)?;
    }
    Ok(())
}

#[unsafe(no_mangle)]
pub extern "system" fn BuildLocalModule(handle: u32) -> u32 {
    run(handle, |s| {
        let arguments = s.get("CustomActionData")?;
        let fields: Vec<_> = arguments.split('|').collect();
        let [language, root, account, elf] = fields.as_slice() else {
            return Err(io::Error::other("Missing module build parameters"));
        };
        let (_, labels) = crate::languages::messages(language, "")?;
        let disc = Path::new(root).join("local/bles00532/disc");
        let account = Path::new(account).join("The Beatle Band");
        s.progress(0, 6)?;
        game_module_builder::build(&disc, Path::new(elf), &account, |stage| {
            let key = match stage {
                Stage::Prepare => "BuildPrepare",
                Stage::Analyze => "BuildAnalyze",
                Stage::TranslatePpu => "BuildPpu",
                Stage::TranslateSpu => "BuildSpu",
                Stage::Compile => "BuildCompile",
                Stage::Activate => "BuildActivate",
            };
            s.action(&labels[key])?;
            s.progress(2, 1)
        })
        .map_err(|error| {
            io::Error::new(
                error.kind(),
                labels["BuildFailed"].replace("[2]", &error.to_string()),
            )
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn upgrades_find_the_legacy_input_without_expanding_fresh_install_search() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        let disc = root.join("local/bles00532/disc");
        std::fs::create_dir_all(&disc)?;
        let legacy = root.join("local/EBOOT.ELF");
        std::fs::write(&legacy, b"invalid fixture")?;
        for edition in [Edition::Europe, Edition::UnitedStates] {
            assert_eq!(adjacent_input(&disc, edition), None);
            assert_eq!(upgrade_input(root, edition).as_ref(), Some(&legacy));
            assert!(executable::read_verified(&legacy, edition).is_err());
        }
        let regional = disc.join("BLUS30282.ELF");
        std::fs::write(&regional, [])?;
        assert_eq!(upgrade_input(root, Edition::UnitedStates), Some(regional));
        assert_eq!(upgrade_input(root, Edition::Europe), Some(legacy));
        Ok(())
    }

    #[test]
    fn source_selection_is_regional_and_limited_to_the_disc_folder() -> io::Result<()> {
        let temp = tempfile::tempdir()?;
        let root = temp.path();
        let image = root.join("disc.iso");
        let metadata = root.join("PS3_GAME/PARAM.SFO");
        std::fs::write(root.join("EBOOT.BIN"), [])?;
        assert_eq!(adjacent_input(&image, Edition::Europe), None);
        let generic = root.join("EBOOT.ELF");
        let us = root.join("BLUS30282.ELF");
        std::fs::write(&generic, [])?;
        std::fs::write(&us, [])?;
        assert_eq!(
            adjacent_input(&image, Edition::UnitedStates),
            Some(us.clone())
        );
        assert_eq!(adjacent_input(&metadata, Edition::Europe), Some(generic));
        assert_eq!(adjacent_input(root, Edition::UnitedStates), Some(us));
        Ok(())
    }
}
