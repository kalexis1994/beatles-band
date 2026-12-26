//! FFI boundary for the PS3Recomp window and pad callbacks.
//! The frame thread owns all drawing. Pad reads and UI events share one control state.
mod desktop;
mod font_shader;
mod instrument;
mod menu;
mod render;
mod vector_prompts;

use input_prompts::controls::Controls;
use std::sync::{LazyLock, Mutex};
#[derive(Default)]
struct Input {
    context: desktop::Context,
    controls: Controls,
    menu: menu::Menu,
}
impl Input {
    fn set_context(&mut self, context: desktop::Context) {
        if self.context != context {
            self.menu.cancel();
            self.controls.clear_desktop();
            self.context = context;
        }
    }

    fn key(&mut self, key: u16, down: bool) -> bool {
        if !down {
            self.controls.release(key);
            return false;
        }
        let Some((device, button)) = self.context.binding(key) else {
            return false;
        };
        self.menu.cancel();
        self.controls.press(key, device, button);
        true
    }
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
    pub extern "C" fn band_control_event(key: u16, down: bool) -> bool {
        state().key(key, down)
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn band_desktop_peripheral() -> instrument::Peripheral {
        instrument::PLAYER_ONE.peripheral()
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn band_scroll(delta: i16) {
        let mut input = state();
        if input.context == desktop::Context::Menu {
            input.menu.cancel();
            input.controls.wheel(delta);
        }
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
            input.set_context(desktop::Context::for_screen(
                *instrument::PLAYER_ONE,
                layout.playing(),
            ));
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

#[cfg(test)]
mod instrument_tests;
