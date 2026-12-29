//! ABI between the Windows PPU runtime and the precomputed initial memory.
#![allow(unsafe_code)]
use ps3_disc::Edition;
use std::{env, path::Path, sync::OnceLock};

// The process hosts exactly one guest. The mounted edition is immutable once
// memory initialization succeeds and before the first PPU worker starts.
static MOUNTED: OnceLock<Edition> = OnceLock::new();

type ReadResource = unsafe extern "C" fn(u32, *mut usize) -> *const u8;

fn load(destination: &mut [u8], read: ReadResource) -> Option<u32> {
    let root = env::var_os("PS3_VFS_ROOT")?;
    let edition = Edition::mounted(Path::new(&root)).ok()?;
    let id = match edition {
        Edition::Europe => 101,
        Edition::UnitedStates => 102,
    };
    let mut length = 0;
    // SAFETY: the host returns a read-only resource in the retained game DLL.
    let resource = unsafe { read(id, &mut length) };
    if resource.is_null() || length > 4 * 1024 * 1024 {
        return None;
    }
    // SAFETY: the loader pins the verified module until the process exits.
    let packed = unsafe { std::slice::from_raw_parts(resource, length) };
    let entry = startup_image::initialize(destination, packed, edition)?;
    MOUNTED.set(edition).ok()?;
    eprintln!(
        "[startup] Initialized {} from compiled tables",
        edition.title_id()
    );
    Some(entry)
}

// SAFETY: the loader calls once after VM allocation and before guest dispatch.
// The VM exclusively owns the writable range and outlives this call. No slice
// is retained. An explicit developer ELF uses the original PS3Recomp loader.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn band_load_disc(vm: *mut u8, length: usize, read: ReadResource) -> u32 {
    if vm.is_null() || length < startup_image::END {
        return 0;
    }
    // SAFETY: the checked guest interval lies entirely inside the allocated VM.
    let memory = unsafe {
        std::slice::from_raw_parts_mut(
            vm.add(startup_image::BASE),
            startup_image::END - startup_image::BASE,
        )
    };
    load(memory, read).unwrap_or(0)
}

// SAFETY: the C ABI passes no pointers. Zero selects the developer ELF path.
#[unsafe(no_mangle)]
pub extern "C" fn band_regional_capacity(in_bytes: bool) -> u32 {
    let Some(&edition) = MOUNTED.get() else {
        return 0;
    };
    if in_bytes {
        startup_image::byte_limit(edition)
    } else {
        startup_image::capacity_kib(edition)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    unsafe extern "C" fn no_resource(_: u32, _: *mut usize) -> *const u8 {
        std::ptr::null()
    }

    #[test]
    fn rejects_missing_or_small_vm_before_borrowing_it() {
        let mut short = [42u8; 4];
        // SAFETY: null is rejected and the second buffer has its declared length.
        unsafe {
            assert_eq!(
                band_load_disc(std::ptr::null_mut(), startup_image::END, no_resource),
                0
            );
            assert_eq!(
                band_load_disc(short.as_mut_ptr(), short.len(), no_resource),
                0
            );
        }
        assert_eq!(short, [42; 4]);
    }
}
