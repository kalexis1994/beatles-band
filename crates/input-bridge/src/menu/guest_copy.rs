//! Windows guard for unmapped or concurrently released PS3Recomp pages.
//! Copy values into our own buffer. Never borrow from mutable guest memory.
use super::super::guest_ui::{BAND_UI, USER_MANAGER};
use std::ffi::c_void;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentProcess() -> *mut c_void;
    fn ReadProcessMemory(
        process: *mut c_void,
        source: *const c_void,
        destination: *mut c_void,
        size: usize,
        copied: *mut usize,
    ) -> i32;
}

pub(super) fn read(base: *const u8, address: u32, buffer: &mut [u8]) -> bool {
    if base.is_null() || !(1..=8192).contains(&buffer.len()) {
        return false;
    }
    let Some(end) = address.checked_add(buffer.len() as u32) else {
        return false;
    };
    if !(address == BAND_UI && end <= BAND_UI + 124
        || address == USER_MANAGER && buffer.len() == 4
        || address >= 0x1000_0000 && end <= 0x2000_0000)
    {
        return false;
    }
    let mut copied = 0;
    let source = base.wrapping_add(address as usize);
    // SAFETY: the OS validates the source in this process. The exclusive
    // slice and count remain valid and writable for the synchronous copy.
    let ok = unsafe {
        ReadProcessMemory(
            GetCurrentProcess(),
            source.cast(),
            buffer.as_mut_ptr().cast(),
            buffer.len(),
            &mut copied,
        )
    };
    ok != 0 && copied == buffer.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guarded_copy_rejects_unknown_ranges_and_unmapped_pages() {
        let bytes = [1u8, 2, 3, 4];
        let base = bytes.as_ptr().wrapping_sub(BAND_UI as usize);
        let mut output = [0; 4];
        assert!(read(base, BAND_UI, &mut output));
        assert_eq!(output, bytes);
        for address in [0, BAND_UI + 1, 0x1fff_ffff, u32::MAX] {
            assert!(!read(base, address, &mut output));
        }
        assert!(!read(std::ptr::null(), BAND_UI, &mut output));
        let unmapped = std::ptr::null::<u8>().wrapping_sub(BAND_UI as usize);
        assert!(!read(unmapped, BAND_UI, &mut output));
        assert!(!read(base, BAND_UI, &mut [0; 125]));
        assert!(!read(base, 0x1000_0000, &mut [0; 8193]));
    }
}
