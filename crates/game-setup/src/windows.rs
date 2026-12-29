//! Per-user Windows Installer actions. No child process or administrative
//! permissions are required. The execute sequence rechecks all UI selections.
mod session;
use session::Session;
use std::{
    io,
    path::{Path, PathBuf},
};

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

fn choose(session: &Session, disc: bool) -> io::Result<()> {
    let title = session.get(if disc { "PickDisc" } else { "PickElf" })?;
    let dialog = rfd::FileDialog::new().set_title(&title);
    let selected = if disc {
        dialog.add_filter(title, &["iso", "img", "sfo"]).pick_file()
    } else {
        dialog.add_filter(title, &["elf"]).pick_file()
    };
    if let Some(path) = selected {
        let value = path
            .to_str()
            .ok_or_else(|| io::Error::other("Invalid Unicode path"))?;
        session.set(if disc { "DISCIMAGE" } else { "GAMEELF" }, value)?;
        if disc && session.get("GAMEELF")?.is_empty() {
            for candidate in companions(&path) {
                if candidate.is_file()
                    && let Some(name) = candidate.to_str()
                {
                    session.set("GAMEELF", name)?;
                    break;
                }
            }
        }
    }
    Ok(())
}

fn companions(path: &Path) -> Vec<PathBuf> {
    let sibling = path.with_file_name("EBOOT.ELF");
    if path
        .file_name()
        .is_some_and(|n| n.eq_ignore_ascii_case("PARAM.SFO"))
    {
        vec![path.with_file_name("USRDIR/EBOOT.ELF"), sibling]
    } else {
        vec![sibling, path.with_extension("elf")]
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn ChooseDisc(handle: u32) -> u32 {
    run(handle, |s| choose(s, true))
}

#[unsafe(no_mangle)]
pub extern "system" fn ChooseExecutable(handle: u32) -> u32 {
    run(handle, |s| choose(s, false))
}

#[unsafe(no_mangle)]
pub extern "system" fn CheckMedia(handle: u32) -> u32 {
    run(handle, |s| {
        let source = s.get("DISCIMAGE")?;
        let elf = s.get("GAMEELF")?;
        s.set("TitleId", "")?;
        let Ok(disc) = crate::Disc::open(Path::new(&source)) else {
            return s.set("MediaIssue", &s.get("InvalidDisc")?);
        };
        s.set("TitleId", disc.edition.title_id())?;
        if crate::verify_executable(disc.edition, Path::new(&elf)).is_err() {
            return s.set(
                "MediaIssue",
                &s.get("InvalidElf")?
                    .replace("{edition}", disc.edition.title_id()),
            );
        }
        if session::free_bytes(&s.get("LocalAppDataFolder")?)? < 5_000_000_000 {
            return s.set("MediaIssue", &s.get("LowSpace")?);
        }
        s.set("MediaIssue", "")
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn ImportDisc(handle: u32) -> u32 {
    run(handle, |s| {
        let data = s.get("CustomActionData")?;
        let parts: Vec<_> = data.split('|').collect();
        let [root, owner, source, elf] = parts.as_slice() else {
            return Err(io::Error::other("Missing installation parameters"));
        };
        if ![root, source, elf]
            .iter()
            .all(|p| Path::new(p).is_absolute())
            || owner.is_empty()
        {
            return Err(io::Error::other(
                "Select a disc image and a readable EBOOT.ELF",
            ));
        }
        let disc = crate::Disc::open(Path::new(source))?;
        let total = disc.files.iter().map(|asset| asset.length).sum::<u64>()
            + crate::disc::executable(disc.edition).length;
        const TICK: u64 = 4 * 1024 * 1024;
        s.progress(0, total.div_ceil(TICK) as i32)?;
        let mut pending = 0;
        crate::install(Path::new(root), disc, Path::new(elf), owner, |bytes| {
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
    })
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

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn companion_search_is_limited_to_the_selected_location() {
        assert_eq!(
            companions(Path::new("D:/Media/Disc.iso")),
            [
                PathBuf::from("D:/Media/EBOOT.ELF"),
                PathBuf::from("D:/Media/Disc.elf")
            ]
        );
        assert_eq!(
            companions(Path::new("D:/Media/PS3_GAME/PARAM.SFO"))[0],
            Path::new("D:/Media/PS3_GAME/USRDIR/EBOOT.ELF")
        );
    }
}
