//! Shared by the buffered Direct3D and Vulkan RSX pipelines.
mod font;
mod legend;
mod outline;
mod shader;

use input_prompts::{controls::Device, symbols};

// Pipeline keys 1..=4 are the device IDs. SDL menus have different
// keyboard bindings from the profile editor and the Windows adapter.
const SDL_KEYBOARD: u32 = 5;

fn shader_profile(device: Device, sdl_menu: bool) -> u32 {
    if sdl_menu && device == Device::Keyboard {
        SDL_KEYBOARD
    } else {
        device as u32
    }
}
use std::{env, path::PathBuf, sync::LazyLock};

static GLYPH_DIR: LazyLock<Option<PathBuf>> =
    LazyLock::new(|| env::var_os("BAND_GLYPH_DIR").map(PathBuf::from));

/// Only immutable built-in artwork belongs in the disc index. Custom legends
/// and SVG overrides still select their own exact shader at draw time.
pub(crate) fn default_shaders(source: &str) -> impl Iterator<Item = String> + '_ {
    [
        Device::Keyboard,
        Device::Mouse,
        Device::Xbox,
        Device::DualSense,
    ]
    .into_iter()
    .filter_map(move |device| {
        let program = shader::program(symbols::bindings(device), None)?;
        shader::replace_sample(source, &program)
    })
}

fn rewrite(buffer: &mut [u8], cells: [&str; symbols::CELL_COUNT]) -> bool {
    crate::fragment_shader::rewrite(buffer, |source| {
        let program = shader::program(cells, GLYPH_DIR.as_deref())
            .or_else(|| shader::program(cells, None))?;
        shader::replace_sample(source, &program)
    })
}

/// # Safety
/// The live display passes a uniquely borrowed, initialized static shader buffer.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn band_vector_shader(
    profile: u64,
    output: *mut u8,
    capacity: usize,
) -> bool {
    if output.is_null() || !(1..=262144).contains(&capacity) {
        return false;
    }
    let custom;
    let cells = match profile {
        1 => symbols::bindings(Device::Keyboard),
        2 => symbols::bindings(Device::Mouse),
        3 => symbols::bindings(Device::Xbox),
        4 => symbols::bindings(Device::DualSense),
        key if key == u64::from(SDL_KEYBOARD) => symbols::sdl_keyboard_bindings(),
        _ => {
            let Some(names) = legend::cells(profile) else {
                return false;
            };
            custom = names;
            custom.each_ref().map(String::as_str)
        }
    };
    // SAFETY: the caller owns this static array for the entire translation.
    let buffer = unsafe { std::slice::from_raw_parts_mut(output, capacity) };
    rewrite(buffer, cells)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_sdl_keyboard_needs_a_distinct_menu_pipeline() {
        assert_eq!(shader_profile(Device::Keyboard, true), SDL_KEYBOARD);
        assert_eq!(
            shader_profile(Device::Keyboard, false),
            Device::Keyboard as u32
        );
        for device in [Device::Mouse, Device::Xbox, Device::DualSense] {
            assert_eq!(shader_profile(device, true), device as u32);
        }
    }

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
