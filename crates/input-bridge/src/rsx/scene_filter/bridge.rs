use super::{precision, specialize};
use std::{ffi::c_char, ptr};

const MAX_SHADER_BYTES: usize = 256 * 1024;

/// # Safety
/// The caller lends the translated pixel program for this call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn band_focus_composite(source: *const u8, length: usize) -> bool {
    if source.is_null() || !(1..MAX_SHADER_BYTES).contains(&length) {
        return false;
    }
    // SAFETY: Live Draw provides the initialized prefix of the shader buffer.
    let bytes = unsafe { std::slice::from_raw_parts(source, length) };
    std::str::from_utf8(bytes)
        .ok()
        .and_then(|source| source.split_once(super::MAIN))
        .and_then(|(_, body)| super::focus_coordinates(body))
        .is_some()
}

/// # Safety
/// The compiler lends the canonical shader for this call. A non-null result
/// is an owned C string and must be released once with band_release_filter.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn band_scene_filter(
    source: *const u8,
    length: usize,
    target: u32,
) -> *mut c_char {
    if source.is_null() || !(1..MAX_SHADER_BYTES).contains(&length) {
        return ptr::null_mut();
    }
    // SAFETY: The live compiler owns the bounded source for this call.
    let bytes = unsafe { std::slice::from_raw_parts(source, length) };
    let Some(shader) = std::str::from_utf8(bytes)
        .ok()
        .and_then(specialize)
        .map(|shader| precision::preserve_gradients(shader, target))
        .filter(|text| text.len() < MAX_SHADER_BYTES)
        .and_then(|text| std::ffi::CString::new(text).ok())
    else {
        return ptr::null_mut();
    };
    shader.into_raw()
}

/// # Safety
/// The pointer must be null or the unchanged, uniquely owned result of
/// band_scene_filter. The compiler may not borrow it after this call.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn band_release_filter(shader: *mut c_char) {
    if !shader.is_null() {
        // SAFETY: Ownership returns to Rust exactly once after compilation.
        drop(unsafe { std::ffi::CString::from_raw(shader) });
    }
}
