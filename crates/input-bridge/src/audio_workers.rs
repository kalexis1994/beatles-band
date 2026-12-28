//! Windows schedules the device callback separately from the two guest
//! workers feeding it. Keep their MMCSS lifetime tied to the host threads.
use std::ffi::c_void;
use windows_sys::Win32::System::Threading::{
    AvRevertMmThreadCharacteristics, AvSetMmThreadCharacteristicsW,
};

fn audio_role(ppu_entry: u64, spu_image: u32) -> Option<&'static str> {
    match (ppu_entry, spu_image) {
        (0x00b8_0e80, 0) => Some("Multistream update"),
        (0, 491_935_361) => Some("Multistream mixer"),
        _ => None,
    }
}

/// Called by a dedicated PPU or asynchronous SPU thread before running its
/// guest entry. A null result leaves the existing SDK scheduling in place.
#[unsafe(no_mangle)]
pub extern "C" fn band_begin_audio_worker(ppu_entry: u64, spu_image: u32) -> *mut c_void {
    let Some(role) = audio_role(ppu_entry, spu_image) else {
        return std::ptr::null_mut();
    };
    if std::env::var_os("BAND_NO_AUDIO_SCHEDULING").is_some() {
        return std::ptr::null_mut();
    }
    let mut index = 0;
    // SAFETY: the UTF-16 literal is terminated and the task index is writable.
    let handle = unsafe { AvSetMmThreadCharacteristicsW(windows_sys::w!("Audio"), &mut index) };
    if handle.is_null() {
        eprintln!("[audio-worker] {role}: {}", std::io::Error::last_os_error());
    } else {
        eprintln!("[audio-worker] {role} registered with MMCSS");
    }
    handle
}

/// # Safety
/// Return a successful registration exactly once on the thread that made it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn band_end_audio_worker(handle: *mut c_void) {
    if !handle.is_null() {
        // SAFETY: the native thread epilogue owns this thread-local registration.
        unsafe {
            AvRevertMmThreadCharacteristics(handle);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_scheduling_to_the_audio_producer_and_its_mixer() {
        assert!(audio_role(0x00b8_0e80, 0).is_some());
        assert!(audio_role(0, 491_935_361).is_some());
        assert!(audio_role(0x00b7_bf28, 0).is_none());
        assert!(audio_role(0, 449_107_338).is_none());
        assert!(audio_role(0x00b8_0e80, 491_935_361).is_none());
    }
}
