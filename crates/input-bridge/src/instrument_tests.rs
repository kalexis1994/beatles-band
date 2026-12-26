use super::{
    Input,
    desktop::Context,
    instrument::{Instrument, Peripheral},
};
use input_prompts::controls::{Button, Device};

#[test]
fn desktop_defaults_to_a_five_fret_instrument_and_keeps_the_gamepad_option() {
    assert_eq!(
        Instrument::default().peripheral(),
        Peripheral {
            class: 1,
            profile: 0x7fff
        }
    );
    assert_eq!(
        Instrument::Gamepad.peripheral(),
        Peripheral {
            class: 0,
            profile: 0
        }
    );
    assert_eq!(
        Context::for_screen(Instrument::Gamepad, true),
        Context::Menu
    );
    assert_eq!(
        Context::for_screen(Instrument::Guitar, false),
        Context::Menu
    );
    assert_eq!(
        Context::for_screen(Instrument::Guitar, true),
        Context::PlayingGuitar
    );
}

fn guitar() -> Input {
    let mut input = Input::default();
    input.set_context(Context::PlayingGuitar);
    input
}

#[test]
fn only_enter_and_f1_activate_the_keyboard_in_the_selector() {
    let mut input = Input::default();
    input.key(13, true);
    input.set_context(Context::SelectingRole);
    assert_eq!(input.controls.read(0), 0);
    input.key(13, false);
    for key in 0..=255 {
        input.key(key, true);
        input.key(key, false);
        let confirm = input.controls.read(0) & Button::Cross as u16 != 0;
        assert_eq!(confirm, matches!(key, 13 | 0x70), "key {key}");
    }
    input.set_context(Context::Menu);
    assert!(!input.key(0x70, true));
}

#[test]
fn both_layouts_reach_the_same_five_frets_in_color_order() {
    let mut input = guitar();
    for (index, (alias, expected)) in [86, 67, 88, 90, 0xa0]
        .into_iter()
        .zip([
            Button::Cross,
            Button::Circle,
            Button::Triangle,
            Button::Square,
            Button::LeftBumper,
        ])
        .enumerate()
    {
        let function_key = 0x70 + index as u16;
        input.key(function_key, true);
        assert_eq!(input.controls.read(0), expected as u16);
        input.key(alias, true);
        input.key(function_key, false);
        assert_eq!(input.controls.read(0), expected as u16);
        input.key(alias, false);
        assert_eq!(input.controls.read(0), 0);
    }
}

#[test]
fn a_chord_stays_held_during_mouse_and_keyboard_strums() {
    let mut input = guitar();
    input.key(0x70, true);
    input.key(0x72, true);
    let chord = Button::Cross as u16 | Button::Triangle as u16;
    for (key, stroke, device) in [
        (1, Button::Down, Device::Mouse),
        (2, Button::Up, Device::Mouse),
        (40, Button::Down, Device::Keyboard),
        (38, Button::Up, Device::Keyboard),
    ] {
        input.key(key, true);
        input.key(key, false);
        assert_eq!(input.controls.read(0), chord | stroke as u16);
        assert_eq!(input.controls.active, device);
        assert_eq!(input.controls.read(0), chord);
    }
    input.controls.clear_desktop();
    assert_eq!(input.controls.read(0), 0);
}

#[test]
fn switching_screens_clears_held_and_pending_notes_without_rebinding_escape_as_red() {
    let mut input = guitar();
    input.key(27, true);
    assert_eq!(input.controls.read(0), Button::Start as u16);
    input.key(0x71, true);
    input.key(1, true);
    input.set_context(Context::Menu);
    input.key(2, true);
    assert_eq!(input.controls.read(0), 0);
    input.key(27, true);
    assert_eq!(input.controls.read(0), Button::Circle as u16);
    input.set_context(Context::PlayingGuitar);
    assert_eq!(
        input.controls.read(Button::Square as u16),
        Button::Square as u16
    );
}
