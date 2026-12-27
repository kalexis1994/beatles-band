//! Each NP reader holds its own immutable name snapshot. None of the
//! keyboard callbacks retain a pointer into a platform event.
use super::profile::{PLAYER_NAME, SAVED};
use std::{
    cell::RefCell,
    ffi::{CString, c_char},
    sync::Arc,
};

#[unsafe(no_mangle)]
pub extern "C" fn band_profile_language() -> *const c_char {
    SAVED
        .as_ref()
        .map_or(std::ptr::null(), |p| p.language.code().as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn band_local_player_name() -> *const c_char {
    // NP's offline getter lends a string through the next call on the
    // same thread. A profile edit cannot invalidate a concurrent reader.
    thread_local! {static SNAPSHOT: RefCell<Option<Arc<CString>>> = const {RefCell::new(None)};}
    SNAPSHOT.with_borrow_mut(|slot| {
        *slot = PLAYER_NAME.snapshot();
        slot.as_ref()
            .map_or(c"PS3Player".as_ptr(), |name| name.as_ptr())
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn band_setup_active() -> bool {
    crate::state().setup.view().is_some()
}

#[unsafe(no_mangle)]
pub extern "C" fn band_name_editor_open() -> bool {
    crate::state()
        .setup
        .view()
        .and_then(|view| view.draft)
        .is_some_and(|edit| edit.request_keyboard)
}

#[cfg(target_os = "linux")]
#[unsafe(no_mangle)]
pub extern "C" fn band_profile_visible() -> bool {
    crate::state().setup.visible
}

#[cfg(target_os = "linux")]
#[unsafe(no_mangle)]
pub extern "C" fn band_linux_keyboard(open: bool) {
    super::linux_keyboard::request(open);
}

#[cfg(target_os = "linux")]
#[unsafe(no_mangle)]
pub extern "C" fn band_player_settings_back() -> bool {
    let mut input = crate::state();
    if input
        .setup
        .candidate()
        .is_some_and(|view| view.in_settings())
    {
        input.controls.active = input_prompts::controls::Device::Keyboard;
        input.setup.key(27);
        return true;
    }
    false
}

fn type_text(text: &str) {
    let mut input = crate::state();
    if input.setup.view().is_none() {
        return;
    }
    input.controls.active = input_prompts::controls::Device::Keyboard;
    if let Some(form) = &mut input.setup.form {
        form.begin_edit(false);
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
