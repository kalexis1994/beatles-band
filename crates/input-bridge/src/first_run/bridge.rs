//! Native profile strings are immutable and process-owned. None of the
//! keyboard callbacks retain a pointer into a platform event.
use super::form::Control;
use super::profile::{PLAYER_NAME, SAVED};
use std::ffi::c_char;

#[unsafe(no_mangle)]
pub extern "C" fn band_profile_language() -> *const c_char {
    SAVED
        .as_ref()
        .map_or(std::ptr::null(), |p| p.language.code().as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn band_local_player_name() -> *const c_char {
    PLAYER_NAME
        .get()
        .map_or(c"PS3Player".as_ptr(), |name| name.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn band_setup_active() -> bool {
    crate::state().setup.view().is_some()
}

fn type_text(text: &str) {
    let mut input = crate::state();
    if input.setup.view().is_none() {
        return;
    }
    if let Some(form) = &mut input.setup.form {
        if form.draft.is_none() {
            form.focus = Control::Name;
        }
        form.hover = None;
        for ch in text.chars() {
            form.append(ch);
        }
    }
}

#[cfg(windows)]
#[unsafe(no_mangle)]
pub extern "C" fn band_setup_character(code: u32) {
    if let Some(ch) = char::from_u32(code)
        && !ch.is_control()
    {
        type_text(ch.encode_utf8(&mut [0; 4]));
    }
}

/// # Safety
/// The SDL adapter lends the full 32-byte text event field for this call.
#[cfg(target_os = "linux")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn band_setup_text(bytes: *const u8) {
    if bytes.is_null() {
        return;
    }
    // SAFETY: the adapter checks the SDL field size at compile time.
    let field = unsafe { std::slice::from_raw_parts(bytes, 32) };
    if let Some(end) = field.iter().position(|&b| b == 0)
        && let Ok(text) = std::str::from_utf8(&field[..end])
    {
        type_text(text);
    }
}
