//! FFI boundary for the PS3Recomp window and pad callbacks.
//! The frame thread owns all drawing. Pad reads and UI events share one control state.
mod controller_profiles;
mod desktop;
mod font_shader;
#[cfg(windows)]
mod gamepads;
mod instrument;
mod local_lobby;
mod menu;
#[allow(unsafe_code)]
mod pad_input;
mod render;
mod ui_locale;
mod vector_prompts;

use input_prompts::controls::Controls;
use std::sync::{LazyLock, Mutex};
#[derive(Default)]
struct Input {
    labels: std::sync::Arc<ui_locale::Labels>,
    lobby: local_lobby::LocalLobby,
    controller_buttons: [u16; local_lobby::PORT_COUNT],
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

static INPUT: LazyLock<Mutex<Input>> = LazyLock::new(|| {
    let mut input = Input::default();
    input.lobby.profiles = controller_profiles::Profiles::from_environment();
    Mutex::new(input)
});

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
    pub extern "C" fn band_active_device() -> u32 {
        let input = state();
        input
            .lobby
            .shared_prompts()
            .unwrap_or(input.controls.active) as u32
    }
}

#[cfg(test)]
mod instrument_tests;
