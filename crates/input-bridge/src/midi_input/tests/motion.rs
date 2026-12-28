use super::*;
use crate::{midi_bindings::WHAMMY, midi_motion::Travel};

fn send(input: &mut MidiInput, profiles: &mut Profiles, bytes: [u8; 3], at: Instant) -> bool {
    let (channel, event) = decode(&bytes).unwrap();
    input.message(profiles, "keys".into(), channel, event, at)
}

fn listen(input: &mut MidiInput, row: usize, column: Column) -> Instant {
    let now = Instant::now();
    input.listening = Some((Cell(Bank::Strings, row, column), now));
    now
}

#[test]
fn low_cc_travel_learns_two_directions_and_reversals_without_midpoint_crossing() {
    let mut input = MidiInput {
        editor: Some("keys".into()),
        ..Default::default()
    };
    let mut profiles = Profiles::from([(
        "keys".into(),
        Profile {
            all: Assignment::Guitar,
            ..Default::default()
        },
    )]);
    let now = listen(&mut input, 5, Column::Primary);
    for value in [17, 18, 16, 17, 20] {
        assert!(!send(&mut input, &mut profiles, [0xb1, 74, value], now));
    }
    assert!(!send(&mut input, &mut profiles, [0xb2, 74, 96], now));
    assert!(send(&mut input, &mut profiles, [0xb1, 74, 22], now));
    let next = listen(&mut input, 6, Column::Alternate);
    assert!(send(&mut input, &mut profiles, [0xb1, 74, 14], next));
    let rows = profiles["keys"].bindings.rows(Bank::Strings);
    assert_eq!(
        rows[5][0],
        Some(Trigger::Motion(Axis::Cc(74), Travel::Rising))
    );
    assert_eq!(
        rows[6][1],
        Some(Trigger::Motion(Axis::Cc(74), Travel::Falling))
    );
    input.editor = None;
    input
        .players
        .entry("keys".into())
        .or_default()
        .set_context(Context::PlayingGuitar, false);
    for (value, expected) in [
        (15, 0),
        (21, 16),
        (32, 0),
        (30, 0),
        (25, 64),
        (7, 0),
        (12, 16),
    ] {
        send(&mut input, &mut profiles, [0xb1, 74, value], next);
        assert_eq!(input.report("keys").buttons, expected);
    }
}

#[test]
fn pitch_direction_is_learned_independently_of_the_strum_action() {
    let mut input = MidiInput {
        editor: Some("keys".into()),
        ..Default::default()
    };
    let mut profiles = Profiles::from([(
        "keys".into(),
        Profile {
            all: Assignment::Guitar,
            ..Default::default()
        },
    )]);
    let now = listen(&mut input, 5, Column::Primary);
    assert!(!send(&mut input, &mut profiles, [0xe1, 1, 64], now));
    assert!(send(&mut input, &mut profiles, [0xe1, 0, 24], now));
    let profile = &profiles["keys"];
    assert!(profile.bindings.valid());
    assert_eq!(
        profile.bindings.rows(Bank::Strings)[5][0],
        Some(Trigger::Motion(Axis::Pitch, Travel::Falling))
    );
    input.editor = None;
    input
        .players
        .entry("keys".into())
        .or_default()
        .set_context(Context::PlayingGuitar, false);
    for (msb, expected) in [
        (64, 0),
        (30, 16),
        (0, 0),
        (40, 0),
        (28, 0),
        (63, 0),
        (97, 64),
        (127, 0),
        (64, 0),
    ] {
        send(&mut input, &mut profiles, [0xe1, 0, msb], now);
        assert_eq!(input.report("keys").buttons, expected);
    }
}

#[test]
fn whammy_learns_an_absolute_fader_and_pitch_and_releases_old_strum_assignments() {
    let mut input = MidiInput {
        editor: Some("keys".into()),
        ..Default::default()
    };
    let mut profiles = Profiles::from([(
        "keys".into(),
        Profile {
            all: Assignment::Guitar,
            ..Default::default()
        },
    )]);
    let now = listen(&mut input, WHAMMY, Column::Primary);
    assert!(!send(&mut input, &mut profiles, [0xb0, 7, 100], now));
    assert!(send(&mut input, &mut profiles, [0xb0, 7, 92], now));
    let next = listen(&mut input, WHAMMY, Column::Alternate);
    assert!(send(&mut input, &mut profiles, [0xe0, 0, 95], next));
    let bindings = &profiles["keys"].bindings;
    assert!(bindings.valid());
    assert_eq!(bindings.rows(Bank::Strings)[5], [None, None]);
    assert_eq!(bindings.rows(Bank::Strings)[6], [None, None]);
    let saved = serde_json::to_string(&profiles).unwrap();
    assert_eq!(serde_json::from_str::<Profiles>(&saved).unwrap(), profiles);
    input.editor = None;
    input
        .players
        .entry("keys".into())
        .or_default()
        .set_context(Context::PlayingGuitar, false);
    for (bytes, expected) in [
        ([0xb0, 7, 64], 129),
        ([0xb0, 7, 127], 255),
        ([0xb0, 7, 0], 0),
        ([0xe0, 127, 127], 255),
        ([0xe0, 0, 64], 0),
        ([0xe0, 0, 0], 255),
    ] {
        send(&mut input, &mut profiles, bytes, next);
        assert_eq!(
            input.report("keys"),
            player::Report {
                buttons: 0,
                whammy: Some(expected)
            }
        );
    }
}

#[test]
fn older_profiles_keep_buttons_and_import_wheel_settings_into_available_cells() {
    let mut old = serde_json::to_value(Profile::default()).unwrap();
    let strings = old["bindings"]["strings"].as_array_mut().unwrap();
    strings.truncate(8);
    strings[5] = serde_json::json!([{"note":45},null]);
    strings[6] = serde_json::json!([null, null]);
    old["bindings"]["general"][2][0] = serde_json::json!({"control":1});
    let profile: Profile = serde_json::from_value(old.clone()).unwrap();
    assert_eq!(
        profile.bindings.rows(Bank::Strings)[5],
        [
            Some(Note(45)),
            Some(Trigger::Motion(Axis::Pitch, Travel::Rising))
        ]
    );
    assert_eq!(profile.bindings.rows(Bank::Strings)[WHAMMY], [None, None]);
    assert!(matches!(
        profile.bindings.button(Bank::General, Control(1)),
        Some(Button::Cross)
    ));
    old["wheels"] = serde_json::json!({"pitch":"whammy","modulation":"off"});
    let swapped: Profile = serde_json::from_value(old).unwrap();
    assert!(
        swapped
            .bindings
            .whammy(Trigger::Motion(Axis::Pitch, Travel::Full))
    );
    assert!(swapped.bindings.valid());
}

#[test]
fn spring_return_does_not_capture_a_different_cell_and_modulation_can_strum() {
    let mut input = MidiInput {
        editor: Some("keys".into()),
        ..Default::default()
    };
    let mut profiles = Profiles::new();
    let now = Instant::now();
    send(&mut input, &mut profiles, [0xe1, 0, 108], now);
    let started = listen(&mut input, 5, Column::Alternate);
    for value in [96, 75, 65, 64] {
        assert!(!send(&mut input, &mut profiles, [0xe1, 0, value], started));
    }
    assert!(!send(&mut input, &mut profiles, [0xb1, 1, 17], started));
    assert!(send(&mut input, &mut profiles, [0xb1, 1, 23], started));
    let bindings = &profiles["keys"].bindings;
    assert_eq!(bindings.rows(Bank::Strings)[WHAMMY], [None, None]);
    assert_eq!(
        bindings.rows(Bank::Strings)[5][1],
        Some(Trigger::Motion(Axis::Cc(1), Travel::Rising))
    );
    assert!(bindings.valid());
}

#[test]
fn clearing_an_axis_survives_reload_and_invalid_travel_and_cc_are_rejected() {
    let mut profile = Profile::default();
    let key = Trigger::Motion(Axis::Pitch, Travel::Rising);
    assert!(
        profile
            .bindings
            .learn(Bank::Strings, 5, Column::Primary, key)
    );
    let json = serde_json::to_value(profile).unwrap();
    let loaded: Profile = serde_json::from_value(json.clone()).unwrap();
    assert_eq!(loaded.bindings.rows(Bank::Strings)[5], [None, None]);
    for invalid in [Trigger::Motion(Axis::Cc(120), Travel::Full), key] {
        let mut broken = json.clone();
        broken["bindings"]["strings"][WHAMMY][0] = serde_json::to_value(invalid).unwrap();
        let loaded: Profile = serde_json::from_value(broken).unwrap();
        assert!(!loaded.bindings.valid());
    }
}

#[test]
fn digital_pedal_releases_after_a_full_press_and_changing_context_resets_analog_values() {
    let mut input = MidiInput {
        editor: Some("keys".into()),
        ..Default::default()
    };
    let mut profiles = Profiles::from([(
        "keys".into(),
        Profile {
            all: Assignment::Guitar,
            ..Default::default()
        },
    )]);
    let start = listen(&mut input, 1, Column::Primary);
    assert!(send(&mut input, &mut profiles, [0xb0, 64, 127], start));
    input.editor = None;
    input
        .players
        .entry("keys".into())
        .or_default()
        .set_context(Context::PlayingGuitar, false);
    for (value, expected) in [(127, true), (65, true), (63, false)] {
        send(&mut input, &mut profiles, [0xb0, 64, value], start);
        assert_eq!(input.report("keys").buttons != 0, expected);
    }
    send(&mut input, &mut profiles, [0xb0, 1, 100], start);
    assert_eq!(input.report("keys").whammy, Some(201));
    input
        .players
        .get_mut("keys")
        .unwrap()
        .set_context(Context::Menu, false);
    assert_eq!(input.report("keys"), player::Report::default());
}
