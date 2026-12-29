//! Per-user Windows Installer actions. No child process or administrative
//! permissions are required. The execute sequence rechecks all UI selections.
mod destination;
mod executable_icon;
mod icon_resources;
mod session;
use session::Session;
use std::{io, path::Path};

fn run(
    handle: u32,
    action: impl FnOnce(&Session) -> io::Result<()> + std::panic::UnwindSafe,
) -> u32 {
    let session = Session(handle);
    match std::panic::catch_unwind(|| action(&session)) {
        Ok(Ok(())) => 0,
        Ok(Err(error)) if error.kind() == io::ErrorKind::Interrupted => 1602,
        Ok(Err(error)) => {
            session.error(25001, &error);
            1603
        }
        Err(_) => 1603,
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn LoadLanguage(handle: u32) -> u32 {
    run(handle, |session| {
        let (tag, labels) = crate::languages::messages(
            &session.get("SETUPLANG")?,
            &session.get("UserLanguageID")?,
        )?;
        session.set("SETUPLANG", tag)?;
        for (id, value) in labels {
            session.set(&format!("Band{id}"), &value)?;
        }
        Ok(())
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn ChooseDisc(handle: u32) -> u32 {
    run(handle, |session| {
        let title = session.get("BandDisc")?;
        if let Some(path) = rfd::FileDialog::new()
            .set_title(&title)
            .add_filter(title, &["iso", "img", "sfo"])
            .pick_file()
        {
            let value = path
                .to_str()
                .ok_or_else(|| io::Error::other("Invalid Unicode path"))?;
            session.set("DISCIMAGE", value)?;
        }
        Ok(())
    })
}

fn local_module(session: &Session) -> io::Result<startup_image::module::VerifiedModule> {
    let root = Path::new(&session.get("LocalAppDataFolder")?).join("The Beatle Band");
    startup_image::module::verify(&root)
}

#[unsafe(no_mangle)]
pub extern "system" fn InspectLocalModule(handle: u32) -> u32 {
    run(handle, |session| {
        let key = if local_module(session).is_ok() {
            "BandModuleReady"
        } else {
            "BandMissingModule"
        };
        session.set("ModuleStatus", &session.get(key)?)
    })
}

// The execute sequence also covers unattended installs and major upgrades.
// Check before InstallInitialize so a missing module leaves the old game intact.
#[unsafe(no_mangle)]
pub extern "system" fn CheckLocalModule(handle: u32) -> u32 {
    run(handle, |session| {
        if local_module(session).is_err() {
            return Err(io::Error::other(session.get("BandMissingModule")?));
        }
        Ok(())
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn CheckMedia(handle: u32) -> u32 {
    run(handle, |s| {
        let source = s.get("DISCIMAGE")?;
        s.set("TitleId", "")?;
        let Ok(disc) = crate::Disc::open(Path::new(&source)) else {
            return s.set("MediaIssue", &s.get("BandWrongDisc")?);
        };
        if local_module(s).is_err() {
            return s.set("MediaIssue", &s.get("BandMissingModule")?);
        }
        s.set("TitleId", disc.edition.title_id())?;
        s.set("MediaIssue", "")
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn ImportDisc(handle: u32) -> u32 {
    localized_action(handle, copy_media)
}

#[unsafe(no_mangle)]
pub extern "system" fn InstallGameIcon(handle: u32) -> u32 {
    localized_action(handle, |_, root| executable_icon::install(Path::new(root)))
}

fn localized_action(handle: u32, action: fn(&Session, &str) -> io::Result<()>) -> u32 {
    run(handle, |s| {
        let data = s.get("CustomActionData")?;
        let (language, arguments) = data
            .split_once('|')
            .ok_or_else(|| io::Error::other("Missing setup language"))?;
        action(s, arguments).map_err(|error| {
            let Ok((_, catalog)) = crate::languages::messages(language, "") else {
                return error;
            };
            match catalog.get("Error") {
                Some(message) => {
                    io::Error::new(error.kind(), message.replace("[2]", &error.to_string()))
                }
                None => error,
            }
        })
    })
}

fn copy_media(s: &Session, arguments: &str) -> io::Result<()> {
    let parts: Vec<_> = arguments.split('|').collect();
    let [root, owner, source] = parts.as_slice() else {
        return Err(io::Error::other("Missing installation parameters"));
    };
    if ![root, source].iter().all(|p| Path::new(p).is_absolute()) || owner.is_empty() {
        return Err(io::Error::other("Select a supported disc image"));
    }
    let disc = crate::Disc::open(Path::new(source))?;
    let total = disc.files.iter().map(|asset| asset.length).sum::<u64>();
    const TICK: u64 = 4 * 1024 * 1024;
    s.progress(0, total.div_ceil(TICK) as i32)?;
    let mut pending = 0;
    crate::install(Path::new(root), disc, owner, |bytes| {
        pending += bytes as u64;
        if pending >= TICK {
            s.progress(2, (pending / TICK) as i32)?;
            pending %= TICK;
        }
        Ok(())
    })?;
    if pending > 0 {
        s.progress(2, 1)?;
    }
    Ok(())
}

#[unsafe(no_mangle)]
pub extern "system" fn RemoveImport(handle: u32) -> u32 {
    run(handle, |s| {
        let data = s.get("CustomActionData")?;
        let (root, owner) = data
            .split_once('|')
            .ok_or_else(|| io::Error::other("Missing cleanup parameters"))?;
        if !Path::new(root).is_absolute() {
            return Err(io::Error::other("Invalid cleanup path"));
        }
        match crate::import::remove_import(Path::new(root), (!owner.is_empty()).then_some(owner)) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            result => result,
        }
    })
}
