//! Only the buffered RSX pipeline calls this adapter, once per new font PSO.
mod outline;
mod shader;

use input_prompts::controls::Device;
use std::{env, path::PathBuf, sync::LazyLock};

static GLYPH_DIR: LazyLock<Option<PathBuf>> =
    LazyLock::new(|| env::var_os("BAND_GLYPH_DIR").map(PathBuf::from));
pub(crate) static ORIGINAL_PAD: LazyLock<bool> =
    LazyLock::new(|| env::var_os("BAND_ORIGINAL_PAD").is_some());

fn rewrite(buffer: &mut [u8], device: Device) -> bool {
    crate::font_shader::rewrite(buffer, |source| {
        let ps = *ORIGINAL_PAD;
        let program = shader::program(device, ps, GLYPH_DIR.as_deref())
            .or_else(|| shader::program(device, ps, None))?;
        shader::replace_sample(source, &program)
    })
}

/// # Safety
/// The live display passes a uniquely borrowed, initialized static shader buffer.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn band_vector_shader(
    profile: u32,
    output: *mut u8,
    capacity: usize,
) -> bool {
    if output.is_null() || !(1..=262144).contains(&capacity) {
        return false;
    }
    let device = match profile {
        1 => Device::Keyboard,
        2 => Device::Mouse,
        3 => Device::Xbox,
        _ => return false,
    };
    // SAFETY: the caller owns this static array for the entire translation.
    let buffer = unsafe { std::slice::from_raw_parts_mut(output, capacity) };
    rewrite(buffer, device)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[allow(unsafe_code)]
    #[test]
    fn rejects_bad_buffers_without_modifying_original() {
        let mut source = *b"unrelated\0";
        // SAFETY: the non-null buffer length is exact. Null is rejected before use.
        unsafe {
            assert!(!band_vector_shader(1, std::ptr::null_mut(), 3));
            assert!(!band_vector_shader(1, source.as_mut_ptr(), source.len()));
        }
        assert_eq!(source, *b"unrelated\0");
    }
}
