use super::*;
use crate::keyboard_settings::Column;
use Button::*;

fn kit() -> Profile {
    let mut profile = Profile {
        all: Assignment::Drums,
        ..Default::default()
    };
    for (row, note) in [38, 42, 47, 49, 36].into_iter().enumerate() {
        profile
            .bindings
            .learn(Bank::Drums, row, Column::Primary, Trigger::Note(note));
    }
    profile
}

#[test]
fn pads_and_their_visible_icons_follow_the_navigation_axis() {
    let profile = kit();
    for (note, vertical, horizontal, icon) in [
        (49, Cross, Cross, "drum-green"),
        (38, Circle, Circle, "drum-red"),
        (42, Up, Left, "drum-yellow"),
        (47, Down, Right, "drum-blue"),
        (36, Start, Start, "instrument-pedal"),
    ] {
        for (context, button) in [
            (Context::Menu, vertical),
            (Context::SelectingRole, horizontal),
        ] {
            assert!(profile.menu_button(9, Trigger::Note(note), context) == Some(button));
            let rendered = profile.menu_hint(button).and_then(glyph).unwrap();
            assert_eq!(rendered.paths, symbols::artwork(icon).unwrap().paths);
        }
    }
}

#[test]
fn cymbal_only_shortcuts_use_the_corresponding_vector_glyph() {
    let mut profile = Profile {
        all: Assignment::Drums,
        ..Default::default()
    };
    for (row, note, action, name) in [
        (5, 42, Up, "cymbal-yellow"),
        (6, 51, Down, "cymbal-blue"),
        (7, 49, Cross, "cymbal-green"),
    ] {
        profile
            .bindings
            .learn(Bank::Drums, row, Column::Alternate, Trigger::Note(note));
        assert!(profile.menu_button(9, Trigger::Note(note), Context::Menu) == Some(action));
        let expected = symbols::artwork(name).unwrap();
        assert_eq!(
            profile.menu_hint(action).and_then(glyph).unwrap().paths,
            expected.paths
        );
    }
}

#[test]
fn explicit_actions_override_the_trigger_and_the_legend() {
    let mut profile = kit();
    profile
        .bindings
        .learn(Bank::General, 3, Column::Alternate, Trigger::Note(49));
    assert!(profile.menu_button(9, Trigger::Note(49), Context::Menu) == Some(Circle));
    assert_eq!(profile.menu_hint(Cross), None);
    assert_eq!(profile.menu_hint(Circle), Some(50));
    profile
        .bindings
        .learn(Bank::Drums, 3, Column::Alternate, Trigger::Note(50));
    assert_eq!(profile.menu_hint(Cross), Some(COLOR_BASE));
}

#[test]
fn only_enabled_channels_offer_instrument_shortcuts() {
    let mut profile = kit();
    profile.per_channel = true;
    assert_eq!(profile.menu_hint(Cross), None);
    profile.channels[2] = Assignment::Bass;
    profile.channels[9] = Assignment::Drums;
    profile
        .bindings
        .learn(Bank::Strings, 0, Column::Primary, Trigger::Note(38));
    let command = |channel| profile.menu_button(channel, Trigger::Note(38), Context::Menu);
    assert!(command(0).is_none());
    assert!(command(2) == Some(Cross));
    assert!(command(9) == Some(Circle));
    assert_eq!(profile.menu_hint(Cross), Some(COLOR_BASE + 4));
}

#[test]
fn the_same_cc_cannot_advertise_a_digital_pad_when_decoded_as_motion() {
    use crate::midi_motion::{Axis, Travel};
    let mut profile = kit();
    profile
        .bindings
        .learn(Bank::Drums, 3, Column::Primary, Trigger::Control(64));
    let movement = Trigger::Motion(Axis::Cc(64), Travel::Rising);
    profile
        .bindings
        .learn(Bank::General, 3, Column::Primary, movement);
    assert_eq!(profile.menu_hint(Cross), None);
    assert_eq!(profile.menu_hint(Circle), Some(movement.glyph_code()));
}

#[test]
fn physical_strum_and_frets_move_on_the_selector_axis_without_mutating_drum_dpad() {
    use crate::local_lobby::LocalLobby;
    use band_lobby::DeviceKind;
    let mut lobby = LocalLobby::default();
    lobby.connection(1, Some(DeviceKind::Guitar));
    lobby.connection(2, Some(DeviceKind::Drums));
    let guitar = lobby.physical_menu(1).unwrap();
    let kit = lobby.physical_menu(2).unwrap();
    assert_eq!(guitar.buttons(Up as u16, true), Left as u16);
    assert_eq!(guitar.buttons(Square as u16, true), Right as u16);
    assert_eq!(kit.buttons(Up as u16, true), Up as u16);
    assert_eq!(kit.buttons(Square as u16, false), Down as u16);
    assert_ne!(guitar.hint(Cross), kit.hint(Cross));
}
