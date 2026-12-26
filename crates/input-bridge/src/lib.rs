//! FFI boundary for the PS3Recomp window and pad callbacks.
//! The frame thread owns all drawing. Pad reads and UI events share one control state.
mod desktop;
mod render;

use input_prompts::controls::Controls;
use std::sync::{LazyLock, Mutex};
static INPUT: LazyLock<Mutex<Controls>> = LazyLock::new(Mutex::default);

fn state() -> std::sync::MutexGuard<'static, Controls> {
    INPUT
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

// SAFETY: these exported names are unique to this static library. Arguments
// are plain integers. Incoming pointers are confined to render.rs.
#[allow(unsafe_code)]
mod exports {
    use super::*;
    #[unsafe(no_mangle)]
    pub extern "C" fn band_control_event(key: u16, down: bool) {
        if !down {
            state().release(key);
            return;
        }
        if let Some((device, button)) = desktop::binding(key) {
            state().press(key, device, button);
        }
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn band_scroll(delta: i16) {
        state().wheel(delta);
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn band_clear_controls() {
        state().clear_desktop();
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn band_pad_report(buttons: u16) -> u16 {
        state().read(buttons)
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn band_guide_state() -> u32 {
        let input = state();
        (input.revision << 8) | input.active as u32
    }
}
