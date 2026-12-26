//! FFI boundary for the PS3Recomp window and pad callbacks.
//! The frame thread owns all drawing. Pad reads and UI events share one control state.
mod desktop;
mod font_shader;
mod menu;
mod render;
mod vector_prompts;

use input_prompts::controls::Controls;
use std::sync::{LazyLock, Mutex};
#[derive(Default)]
struct Input {
    controls: Controls,
    menu: menu::Menu,
}
static INPUT: LazyLock<Mutex<Input>> = LazyLock::new(Mutex::default);

fn state() -> std::sync::MutexGuard<'static, Input> {
    INPUT
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

// SAFETY: these exported names are unique to this static library. Arguments
// are plain integers. Incoming pointers are confined to the render and menu adapters.
#[allow(unsafe_code)]
mod exports {
    use super::*;
    #[unsafe(no_mangle)]
    pub extern "C" fn band_control_event(key: u16, down: bool) {
        if !down {
            state().controls.release(key);
            return;
        }
        if let Some((device, button)) = desktop::binding(key) {
            let mut input = state();
            input.menu.cancel();
            input.controls.press(key, device, button);
        }
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn band_scroll(delta: i16) {
        let mut input = state();
        input.menu.cancel();
        input.controls.wheel(delta);
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn band_clear_controls() {
        let mut input = state();
        input.menu.cancel();
        input.controls.clear_desktop();
    }
    #[unsafe(no_mangle)]
    pub extern "C-unwind" fn band_pad_report(
        buttons: u16,
        guest_base: *mut u8,
        call: menu::GuestCall,
    ) -> u16 {
        let poll = menu::Poll::new(guest_base, call);
        let layout = poll.snapshot();
        let action = {
            let mut input = state();
            input.menu.publish(layout);
            let (report, wheel) = input.controls.read_with_wheel(buttons);
            if report == 0 {
                input.menu.read()
            } else {
                input.menu.cancel();
                let Some(action) = wheel.and_then(|delta| input.menu.scroll(delta)) else {
                    return report;
                };
                action
            }
        };
        poll.dispatch(action)
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn band_active_device() -> u32 {
        state().controls.active as u32
    }
}
