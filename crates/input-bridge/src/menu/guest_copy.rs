//! Platform guard for unmapped or concurrently released PS3Recomp pages.
//! Copy values into our own buffer. Never borrow from mutable guest memory.
use super::super::{
    BAND_UI,
    guest_ui::{PAD_TABLE, PAD_TABLE_BYTES, SESSION_MANAGER, USER_MANAGER},
};
#[cfg(target_os = "linux")]
#[path = "linux_guest_copy.rs"]
mod linux_guest_copy;

#[cfg(windows)]
use std::ffi::c_void;

#[cfg(windows)]
#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetCurrentProcess() -> *mut c_void;
    fn WriteProcessMemory(
        process: *mut c_void,
        destination: *mut c_void,
        source: *const c_void,
        size: usize,
        copied: *mut usize,
    ) -> i32;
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
    #[cfg(all(windows, feature = "song-benchmark"))]
    if address == super::super::guest_ui::guitar_effects::ARCHIVE && buffer.len() == 4 {
        return read_mapped(base.wrapping_add(address as usize), buffer);
    }
    if address == super::super::guest_ui::guitar_processor::GAME_MODE && buffer.len() == 4 {
        return read_mapped(base.wrapping_add(address as usize), buffer);
    }
    if !(address == BAND_UI && end <= BAND_UI + 124
        || address == super::super::guest_ui::PERFORMER_HOOK && buffer.len() == 4
        || address == super::super::feedback::THE_SYNTH && buffer.len() == 4
        || address == super::super::guest_ui::locale::LOCALE && buffer.len() == 12
        || address == super::super::guest_ui::locale::LANGUAGE && buffer.len() == 4
        || matches!(address, USER_MANAGER | SESSION_MANAGER) && buffer.len() == 4
        || super::super::guest_ui::song_manager::refresh::readable(address, buffer.len())
        || address == PAD_TABLE && buffer.len() == PAD_TABLE_BYTES
        || address >= 0x1000_0000 && end <= 0x2000_0000)
    {
        return false;
    }
    read_mapped(base.wrapping_add(address as usize), buffer)
}

fn read_mapped(source: *const u8, buffer: &mut [u8]) -> bool {
    #[cfg(target_os = "linux")]
    return linux_guest_copy::read(source, buffer);
    #[cfg(windows)]
    return read_windows(source, buffer);
}

#[path = "startup_logos.rs"]
mod startup_logos;

#[cfg(windows)]
fn read_windows(source: *const u8, buffer: &mut [u8]) -> bool {
    let mut copied = 0;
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

// Only for port-owned guest allocations (message fields, caption buffers
// and the local transform of independently constructed settings buttons).
// Game-owned scene properties use the validated stage path below.
pub(super) fn initialize(base: *mut u8, address: u32, bytes: &[u8]) -> bool {
    matches!(bytes.len(), 4 | 24 | 128) && copy_to_guest(base, address, bytes)
}

// The stage reader validates the complete object graph and keeps these
// edits on the PPU thread. Never accept arbitrary addresses from the UI.
pub(super) fn stage_property(base: *mut u8, edit: super::super::guest_ui::stage::Property) -> bool {
    let (address, bytes) = edit.bytes();
    copy_to_guest(base, address, bytes)
}

// The three BLES00532 device records each own an eight-byte CellMicInputFormat.
pub(super) fn microphone_output(base: *mut u8, address: u32, bytes: &[u8]) -> bool {
    if base.is_null() || bytes.is_empty() || bytes.len() > 24576 || !address.is_multiple_of(2) {
        return false;
    }
    let Some(end) = address.checked_add(bytes.len() as u32) else {
        return false;
    };
    if !(matches!(address, 0x00c1_d360 | 0x00c1_d390 | 0x00c1_d3c0) && bytes.len() == 8
        || address >= 0x1000_0000 && end <= 0x2000_0000
        || address >= 0x0fef_0000 && end <= 0x0ff0_0000
        || address >= 0xd000_0000 && end <= 0xe000_0000)
    {
        return false;
    }
    let destination = base.wrapping_add(address as usize);
    #[cfg(target_os = "linux")]
    return linux_guest_copy::write(destination, bytes);
    #[cfg(windows)]
    return write_windows(destination, bytes);
}

fn copy_to_guest(base: *mut u8, address: u32, bytes: &[u8]) -> bool {
    if base.is_null()
        || !matches!(bytes.len(), 1 | 4 | 12 | 24 | 128)
        || !address.is_multiple_of(4)
        || !(0x1000_0000..=0x2000_0000 - bytes.len() as u32).contains(&address)
    {
        return false;
    }
    let destination = base.wrapping_add(address as usize);
    #[cfg(target_os = "linux")]
    return linux_guest_copy::write(destination, bytes);
    #[cfg(windows)]
    return write_windows(destination, bytes);
}

#[cfg(windows)]
fn write_windows(destination: *mut u8, bytes: &[u8]) -> bool {
    let mut written = 0;
    // SAFETY: the OS checks the destination mapping. The source and
    // output count remain live for the entire synchronous copy.
    let ok = unsafe {
        WriteProcessMemory(
            GetCurrentProcess(),
            destination.cast(),
            bytes.as_ptr().cast(),
            bytes.len(),
            &mut written,
        )
    };
    ok != 0 && written == bytes.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn microphone_format_stack_and_sample_destinations_are_bounded() {
        let mut scratch = [0u8; 16];
        for address in [
            0x00c1_d360,
            0x00c1_d390,
            0x00c1_d3c0,
            0x0fef_e6e0,
            0x1200_0000,
            0xd001_0000,
        ] {
            let base = scratch.as_mut_ptr().wrapping_sub(address as usize);
            assert!(microphone_output(base, address, &[7; 8]));
            assert_eq!(scratch[..8], [7; 8]);
            scratch.fill(0);
        }
        for address in [
            0,
            0x00c1_d362,
            0x00c1_d3f0,
            0x0fef_fffc,
            0x1fff_fffe,
            0x1000_0001,
            u32::MAX - 1,
        ] {
            let base = scratch.as_mut_ptr().wrapping_sub(address as usize);
            assert!(!microphone_output(base, address, &[7; 8]));
        }
        assert!(!microphone_output(
            scratch.as_mut_ptr(),
            0x1000_0000,
            &[0; 24577]
        ));
        assert_eq!(scratch, [0; 16]);
    }

    #[cfg(all(windows, feature = "song-benchmark"))]
    #[test]
    fn archive_access_is_limited_to_the_pointer() {
        use super::super::super::guest_ui::guitar_effects::ARCHIVE;
        let bytes = [1, 2, 3, 4, 5u8];
        let base = bytes.as_ptr().wrapping_sub(ARCHIVE as usize);
        assert!(read(base, ARCHIVE, &mut [0; 4]));
        assert!(!read(base, ARCHIVE, &mut [0; 5]));
        assert!(!read(base, ARCHIVE + 1, &mut [0; 4]));
    }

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
        let mut scratch = [0u8; 128];
        let allocated = scratch.as_mut_ptr().wrapping_sub(0x1000_0000);
        assert!(!initialize(allocated, 0x1000_0001, &[1; 128]));
        assert!(!initialize(allocated, 0x1fff_ffc0, &[1; 128]));
        assert!(!initialize(allocated, 0x1000_0000, &[1; 127]));
        assert!(initialize(allocated, 0x1000_0000, &[2; 128]));
        assert_eq!(scratch, [2; 128]);
        let pads = [7; PAD_TABLE_BYTES];
        let base = pads.as_ptr().wrapping_sub(PAD_TABLE as usize);
        let mut table = [0; PAD_TABLE_BYTES];
        assert!(read(base, PAD_TABLE, &mut table));
        assert_eq!(table, pads);
        assert!(!read(base, PAD_TABLE, &mut output));
        assert!(!read(base, PAD_TABLE + 1, &mut table));
        assert!(!read(base, 0x1000_0000, &mut [0; 8193]));
    }
}
