//! Windows resource calls operate on a staged copy of the unsigned engine.
use crate::disc_icon::IconGroup;
use std::{io, os::windows::ffi::OsStrExt, path::Path, ptr};
use windows_sys::Win32::{
    Foundation::FreeLibrary,
    System::LibraryLoader::*,
    UI::{
        Shell::{SHCNE_UPDATEITEM, SHCNF_PATHW, SHChangeNotify},
        WindowsAndMessaging::{RT_GROUP_ICON, RT_ICON},
    },
};

fn wide(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain([0]).collect()
}

fn resources(group: &IconGroup) -> impl Iterator<Item = (*const u16, *const u16, &[u8])> {
    group
        .frames
        .iter()
        .map(|(id, png)| {
            (
                RT_ICON,
                ptr::without_provenance(usize::from(*id)),
                png.as_slice(),
            )
        })
        .chain([(
            RT_GROUP_ICON,
            ptr::without_provenance(1),
            group.directory.as_slice(),
        )])
}

pub(super) fn write(path: &Path, group: &IconGroup) -> io::Result<()> {
    // SAFETY: the path is terminated. The update handle is private to this
    // function and finalized exactly once. The resource IDs are MAKEINTRESOURCE
    // values. All frame buffers remain alive through EndUpdateResourceW.
    unsafe {
        let update = BeginUpdateResourceW(wide(path).as_ptr(), 0);
        if update.is_null() {
            return Err(io::Error::last_os_error());
        }
        for (kind, name, bytes) in resources(group) {
            if UpdateResourceW(
                update,
                kind,
                name,
                0,
                bytes.as_ptr().cast(),
                bytes.len() as u32,
            ) == 0
            {
                let error = io::Error::last_os_error();
                EndUpdateResourceW(update, 1);
                return Err(error);
            }
        }
        if EndUpdateResourceW(update, 0) == 0 {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(())
}

pub(super) fn matches(path: &Path, group: &IconGroup) -> io::Result<bool> {
    // SAFETY: map as data only. Each bounded view of an OS resource is
    // consumed before the module is released. No entry point is invoked.
    unsafe {
        let module = LoadLibraryExW(
            wide(path).as_ptr(),
            ptr::null_mut(),
            LOAD_LIBRARY_AS_DATAFILE_EXCLUSIVE,
        );
        if module.is_null() {
            return Err(io::Error::last_os_error());
        }
        let found = resources(group).all(|(kind, name, expected)| {
            let info = FindResourceW(module, name, kind);
            if info.is_null() || SizeofResource(module, info) as usize != expected.len() {
                return false;
            }
            let handle = LoadResource(module, info);
            if handle.is_null() {
                return false;
            }
            let bytes = LockResource(handle).cast::<u8>();
            !bytes.is_null() && std::slice::from_raw_parts(bytes, expected.len()) == expected
        });
        FreeLibrary(module);
        Ok(found)
    }
}

pub(super) fn notify_shell(path: &Path) {
    // SAFETY: SHCNF_PATHW consumes a terminated path during this call.
    unsafe {
        SHChangeNotify(
            SHCNE_UPDATEITEM as i32,
            SHCNF_PATHW,
            wide(path).as_ptr().cast(),
            ptr::null(),
        );
    }
}
