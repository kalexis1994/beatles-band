//! Native callbacks copy the input before returning and serialize into
//! a caller-owned buffer. Driver objects never cross the Rust boundary.
use super::{Archive, MAX_BYTES};
use crate::rsx::pipeline_cache::storage;
use std::{io, ptr};

type Restore = extern "C" fn(*const u8, usize) -> bool;
type Serialize = extern "C" fn(*mut u8, usize) -> bool;

#[unsafe(no_mangle)]
pub extern "C" fn band_open_driver_archive(restore: Restore) -> *mut Archive {
    let Some(directory) = storage::directory() else {
        return ptr::null_mut();
    };
    let archive = match Archive::open(&directory) {
        Ok(archive) => archive,
        Err(error) => {
            eprintln!("[pipelines] Cannot open driver cache: {error}");
            return ptr::null_mut();
        }
    };
    let loaded = match archive.load() {
        Ok(bytes) => restore(bytes.as_ptr(), bytes.len()),
        Err(error) => {
            if error.kind() != io::ErrorKind::NotFound {
                eprintln!("[pipelines] Resetting driver cache: {error}");
            }
            false
        }
    };
    if !loaded && !restore(ptr::null(), 0) {
        return ptr::null_mut();
    }
    Box::into_raw(Box::new(archive))
}

#[unsafe(no_mangle)]
pub extern "C" fn band_save_driver_archive(
    archive: &Archive,
    size: usize,
    serialize: Serialize,
) -> bool {
    if !(1..=MAX_BYTES).contains(&size) {
        eprintln!("[pipelines] Driver cache size out of range: {size}");
        return false;
    }
    let mut bytes = vec![0; size];
    if !serialize(bytes.as_mut_ptr(), size) {
        return false;
    }
    if let Err(error) = archive.save(&bytes) {
        eprintln!("[pipelines] Cannot save driver cache: {error}");
        return false;
    }
    true
}

/// # Safety
/// The renderer returns the archive once, after the last snapshot.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn band_close_driver_archive(archive: *mut Archive) {
    if !archive.is_null() {
        // SAFETY: paired with the unique allocation in band_open_driver_archive.
        drop(unsafe { Box::from_raw(archive) });
    }
}
