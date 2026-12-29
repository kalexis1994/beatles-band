//! Request consent before the transaction and only erase files at commit.
mod dialog;
use super::run;
use crate::user_cleanup::{CATEGORIES, Selection};
use std::{ffi::OsString, io, os::windows::ffi::OsStringExt, path::PathBuf, ptr};
use windows_sys::Win32::UI::Shell::{CSIDL_LOCAL_APPDATA, SHGetFolderPathW};

fn account_directory() -> io::Result<PathBuf> {
    let mut buffer = [0u16; 260];
    // SAFETY: SHGetFolderPathW writes at most MAX_PATH UTF-16 code units.
    // A null token selects the impersonated user of this per-user MSI.
    let result = unsafe {
        SHGetFolderPathW(
            ptr::null_mut(),
            CSIDL_LOCAL_APPDATA as i32,
            ptr::null_mut(),
            0,
            buffer.as_mut_ptr(),
        )
    };
    if result != 0 {
        return Err(io::Error::other("Cannot locate local application data"));
    }
    let length = buffer
        .iter()
        .position(|c| *c == 0)
        .ok_or_else(|| io::Error::other("Invalid account path"))?;
    Ok(PathBuf::from(OsString::from_wide(&buffer[..length])))
}

#[unsafe(no_mangle)]
pub extern "system" fn AskUserCleanup(handle: u32) -> u32 {
    run(handle, |s| {
        s.set("EraseUserData", "")?;
        let labels = CATEGORIES
            .iter()
            .map(|(key, _)| s.get(&format!("Band{key}")))
            .collect::<io::Result<Vec<_>>>()?;
        let Some(selection) = dialog::select(
            &s.get("BandEraseIntro")?,
            &labels,
            &s.get("BandKeepAll")?,
            &s.get("BandEraseReview")?,
        ) else {
            return Ok(());
        };
        let mut question = s.get("BandEraseQuestion")?;
        for (index, label) in labels.iter().enumerate() {
            if selection.includes(index) {
                question.push_str("\n  • ");
                question.push_str(label);
            }
        }
        if s.confirm_deletion(&question) {
            s.set("EraseUserData", &selection.bits().to_string())?;
        }
        Ok(())
    })
}

#[unsafe(no_mangle)]
pub extern "system" fn EraseUserData(handle: u32) -> u32 {
    run(handle, |s| {
        if let Ok(bits) = s.get("CustomActionData")?.parse()
            && let Some(selection) = Selection::from_bits(bits)
        {
            selection.erase(&account_directory()?)?;
        }
        Ok(())
    })
}
