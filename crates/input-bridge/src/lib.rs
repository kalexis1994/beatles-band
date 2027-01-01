//! FFI boundary for the PS3Recomp window and pad callbacks.
//! The frame thread owns all drawing. Pad reads and UI events share one control state.
#[cfg(any(windows, target_os = "linux", test))]
mod animation;
mod audio;
#[cfg(windows)]
#[allow(unsafe_code)]
mod audio_workers;
#[cfg(feature = "song-benchmark")]
mod benchmark;
mod binding_grid;
mod control_preferences;
mod controller_profiles;
mod desktop;
mod display;
mod display_art;
mod drum_surface;
mod first_run;
mod fragment_shader;
#[cfg(any(windows, test))]
mod frame_clock;
mod game_settings;
mod gamepad_bindings;
mod gamepad_glyph;
#[cfg(windows)]
mod gamepads;
#[cfg(any(windows, test))]
mod guitar;
mod instrument;
mod instrument_bindings;
mod instrument_menu;
mod intro;
mod keyboard_settings;
mod local_lobby;
mod menu;
mod menu_stick;
#[allow(unsafe_code)]
mod song_content;
use local_lobby::microphones;
#[cfg(any(windows, test))]
mod guitar_hero_drums;
mod midi_bindings;
mod midi_input;
#[cfg(any(windows, target_os = "linux", test))]
mod midi_inputs;
mod midi_motion;
mod midi_profiles;
#[allow(unsafe_code)]
mod pad_input;
mod performance;
#[cfg(any(windows, target_os = "linux"))]
mod performance_overlay;
mod render;
#[cfg(any(windows, target_os = "linux", test))]
mod render_pacing;
#[cfg(any(windows, test))]
mod rock_band_drums;
mod rsx;
mod settings_art;
mod ui_locale;
#[cfg(any(windows, test))]
mod usb_drums;
mod vector_prompts;
#[cfg(any(windows, test))]
mod virtual_drums;

use input_prompts::controls::{Controls, Device};
use std::sync::{LazyLock, Mutex};
#[derive(Default)]
struct Input {
    live_tracks: menu::live_track::Session,
    drums: menu::pro_drums::Session,
    #[cfg(windows)]
    virtual_drums: Option<virtual_drums::Kit>,
    stage: performance::Stage,
    audio: audio::Settings,
    display: display::Display,
    display_art: Option<display_art::Artwork>,
    setup: first_run::Setup,
    game_settings: game_settings::GameSettings,
    intro: intro::Sequence,
    labels: std::sync::Arc<ui_locale::Labels>,
    lobby: local_lobby::LocalLobby,
    microphones: microphones::Discovery,
    last_controller: Option<usize>,
    controller_buttons: [u16; local_lobby::PORT_COUNT],
    menu_presses: [instrument_menu::MenuPress; local_lobby::PORT_COUNT],
    menu_sticks: [menu_stick::MenuStick; local_lobby::PORT_COUNT],
    routed_reports: [Option<pad_input::ControllerReport>; local_lobby::PORT_COUNT],
    pad_capture: Option<(usize, instrument_bindings::InstrumentKeys, usize)>,
    context: desktop::Context,
    controls: Controls,
    keyboard: keyboard_settings::KeyboardSettings,
    midi_profiles: midi_profiles::Profiles,
    midi: midi_input::MidiInput,
    controls_changed: bool,
    captured_click: bool,
    settings_art: Option<settings_art::SettingsArt>,
    updates: menu::updates::Updates,
    song_dialog: Option<menu::SongDialog>,
    quickplay_songs: song_library::quickplay::Report,
    binding_scroll: menu::BindingScroll,
    menu: menu::Menu,
}
impl Input {
    fn prompt_device(&self) -> Device {
        self.lobby.shared_prompts().unwrap_or(self.controls.active)
    }

    fn gameplay_buttons(&self, port: usize, buttons: u16) -> u16 {
        use instrument::Instrument;
        use instrument_bindings::InstrumentKeys;
        let Some(layout) = self.lobby.profiles.layout(port) else {
            return buttons;
        };
        let group = match self.lobby.instrument(port, Instrument::Guitar) {
            Instrument::Drums => InstrumentKeys::Drums,
            Instrument::Guitar => InstrumentKeys::Strings,
            Instrument::Gamepad => return buttons,
        };
        layout.translate(group, buttons)
    }

    fn capturing(&self) -> bool {
        self.keyboard.listening.is_some()
            || self.pad_capture.is_some()
            || self.midi.listening.is_some()
    }

    fn set_context(&mut self, context: desktop::Context) {
        if self.context != context {
            self.menu.cancel();
            self.controls.clear_desktop();
            self.routed_reports[0] = None;
            #[cfg(windows)]
            if let Some(kit) = &mut self.virtual_drums {
                kit.clear();
            }
            self.context = context;
        }
    }

    fn key(&mut self, key: u16, down: bool) -> bool {
        // Text entry and rebinding retain keyboard priority. Always forward
        // releases so a fret cannot stay down when one of those screens opens.
        #[cfg(windows)]
        if (!down || (self.setup.view().is_none() && !self.capturing()))
            && gamepads::virtual_key(key, down)
            && down
        {
            return true;
        }
        #[cfg(windows)]
        if self.context == desktop::Context::PlayingDrums
            && (!down || (self.setup.view().is_none() && !self.capturing()))
            && let Some(kit) = &mut self.virtual_drums
            && kit.key(key, down)
        {
            return true;
        }
        if down && key == 13 && self.intro.skip_once() {
            return true;
        }
        if self.setup.view().is_some() {
            if down {
                self.controls.active = desktop::key_device(key);
                self.setup.key(key);
            }
            return true;
        }
        if !down {
            if key == 1 {
                self.captured_click = false;
            }
            self.controls.release(key);
            return false;
        }
        if self.pad_capture.is_some() || self.midi.listening.is_some() {
            if key == 27 {
                self.pad_capture = None;
                self.midi.listening = None;
            }
            self.menu.cancel();
            return true;
        }
        if self.context == desktop::Context::Menu && self.keyboard.capture(key) {
            self.captured_click |= key == 1;
            self.controls_changed |= key != 27 && self.keyboard.listening.is_none();
            self.menu.cancel();
            return true;
        }
        let Some((device, button)) = self.keyboard.binding(self.context, key) else {
            return false;
        };
        self.menu.cancel();
        self.last_controller = None;
        self.controls.press(key, device, button);
        true
    }
}

static INPUT: LazyLock<Mutex<Input>> = LazyLock::new(|| {
    let game_settings = game_settings::GameSettings::load();
    let mut input = Input {
        #[cfg(windows)]
        virtual_drums: virtual_drums::Kit::from_environment(),
        setup: first_run::Setup::boot(),
        intro: intro::Sequence::boot(game_settings.enabled(game_settings::GameOption::SkipIntro)),
        game_settings,
        microphones: microphones::Discovery::start(),
        ..Input::default()
    };
    input.lobby.profiles = controller_profiles::Profiles::from_environment();
    input.audio = audio::startup();
    input.lobby.microphones.prefer(input.audio.microphone);
    control_preferences::restore(&mut input);
    Mutex::new(input)
});

fn state() -> std::sync::MutexGuard<'static, Input> {
    #[cfg(feature = "song-benchmark")]
    benchmark::start();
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
        #[cfg(windows)]
        if key == 0x78 && down {
            let input = state();
            if input.display.preview_active() {
                return true;
            }
            if !input.capturing() && input.keyboard.binding(input.context, key).is_none() {
                drop(input);
                let visible = crate::performance_overlay::cycle();
                let mut input = state();
                input.display.current.show_performance = visible;
                if let Some(pending) = &mut input.display.pending {
                    pending.show_performance = visible;
                }
                return true;
            }
        }
        state().key(key, down)
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn band_scroll(x: f32, y: f32, delta: i16) {
        state().wheel([x, y], delta);
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn band_clear_controls() {
        let mut input = state();
        #[cfg(windows)]
        if let Some(kit) = &mut input.virtual_drums {
            kit.clear();
        }
        #[cfg(windows)]
        for port in 1..=gamepads::clear_virtual_keys() {
            input.routed_reports[port] = None;
            input.controller_buttons[port] = 0;
            input.menu_presses[port] = Default::default();
        }
        input.menu.cancel();
        input.controls.clear_desktop();
        input.routed_reports[0] = None;
        input.keyboard.listening = None;
        input.pad_capture = None;
        input.midi.clear();
        input.captured_click = false;
        input.binding_scroll = Default::default();
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn band_active_device() -> u32 {
        state().prompt_device() as u32
    }
}

#[cfg(test)]
mod instrument_tests;
