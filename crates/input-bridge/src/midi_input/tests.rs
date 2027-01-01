use super::Trigger::{Control, Note};
use super::*;

#[test]
fn only_supported_short_messages_produce_buttons() {
    assert_eq!(
        decode(&[0x99, 0, 100]),
        Some((9, Message::Press(Note(0), 100)))
    );
    assert_eq!(
        decode(&[0x9f, 127, 0]),
        Some((15, Message::Release(Note(127))))
    );
    assert_eq!(
        decode(&[0x80, 60, 127]),
        Some((0, Message::Release(Note(60))))
    );
    assert_eq!(
        decode(&[0xb0, 64, 64]),
        Some((0, Message::Axis(Axis::Cc(64), 64)))
    );
    assert_eq!(
        decode(&[0xb0, 64, 63]),
        Some((0, Message::Axis(Axis::Cc(64), 63)))
    );
    for bytes in [
        &[0x90, 64][..],
        &[0x90, 128, 32],
        &[0xc0, 20, 4],
        &[0xb0, 121, 0],
    ] {
        assert_eq!(decode(bytes), None);
    }
}

#[test]
fn capture_is_scoped_to_the_selected_port_and_only_accepts_new_presses() {
    let now = Instant::now();
    let mut input = MidiInput {
        editor: Some("kit".into()),
        listening: Some((Cell(Bank::Drums, 4, Column::Alternate), now)),
        ..Default::default()
    };
    let mut profiles = Profiles::new();
    let press = Message::Press(Note(36), 96);
    assert!(!input.message(&mut profiles, "keys".into(), 9, press, now));
    assert!(!input.message(
        &mut profiles,
        "kit".into(),
        9,
        press,
        now - std::time::Duration::from_millis(2)
    ));
    assert!(!input.message(
        &mut profiles,
        "kit".into(),
        9,
        Message::Release(Note(36)),
        now
    ));
    assert!(input.message(&mut profiles, "kit".into(), 9, press, now));
    assert_eq!(
        profiles["kit"].bindings.rows(Bank::Drums)[4],
        [None, Some(Note(36))]
    );
    assert!(!input.message(&mut profiles, "kit".into(), 9, press, now));
    assert!(input.listening.is_none());
    assert_eq!(input.report("kit").buttons, 0);
}

#[test]
fn each_bank_has_independent_swappable_bindings_and_can_clear_a_cell() {
    use Column::*;
    let mut profile = Profile::default();
    let map = &mut profile.bindings;
    for bank in Bank::ALL {
        assert_eq!(
            bank.captions(&Default::default()).len(),
            map.rows(bank).len()
        );
        assert!(map.learn(bank, 0, Primary, Note(0)));
        assert!(map.learn(bank, 1, Alternate, Control(10)));
        assert!(map.learn(bank, 0, Primary, Control(10)));
        assert_eq!(map.rows(bank)[1][1], Some(Note(0)));
        assert!(map.learn(bank, 0, Primary, Control(10)));
        assert_eq!(map.rows(bank)[0], [None, None]);
        assert!(!map.learn(bank, 99, Primary, Note(42)));
        assert!(map.valid());
    }
    assert_eq!(
        serde_json::from_str::<Profile>(&serde_json::to_string(&profile).unwrap()).unwrap(),
        profile
    );
}

#[test]
fn short_hits_survive_polling_and_alternate_holds_release_independently() {
    let mut input = MidiInput::default();
    input
        .players
        .entry("kit".into())
        .or_default()
        .set_context(Context::PlayingDrums, false);
    let mut profile = Profile {
        per_channel: true,
        ..Default::default()
    };
    profile.channels[9] = Assignment::Drums;
    profile
        .bindings
        .learn(Bank::Drums, 4, Column::Primary, Note(36));
    profile
        .bindings
        .learn(Bank::Drums, 4, Column::Alternate, Control(64));
    let mut profiles = Profiles::from([("kit".into(), profile)]);
    let kick = Button::LeftBumper as u16;
    let mut send = |input: &mut MidiInput, channel, message| {
        input.message(
            &mut profiles,
            "kit".into(),
            channel,
            message,
            Instant::now(),
        );
    };
    send(&mut input, 0, Message::Press(Note(36), 96));
    assert_eq!(input.report("kit").buttons, 0);
    send(&mut input, 9, Message::Press(Note(36), 96));
    send(&mut input, 9, Message::Release(Note(36)));
    assert_eq!(input.report("kit").buttons, kick);
    assert_eq!(input.report("kit").buttons, 0);
    send(&mut input, 9, Message::Press(Note(36), 96));
    send(&mut input, 9, Message::Press(Control(64), 127));
    assert_eq!(input.report("kit").buttons, kick);
    send(&mut input, 9, Message::Release(Note(36)));
    assert_eq!(input.report("kit").buttons, kick);
    input.disconnect("kit");
    assert_eq!(input.report("kit").buttons, 0);
}

#[test]
fn general_navigation_does_not_strum_and_the_active_role_filters_strings() {
    let mut profile = Profile {
        all: Assignment::Bass,
        ..Default::default()
    };
    profile
        .bindings
        .learn(Bank::Strings, 0, Column::Primary, Note(60));
    for row in 0..8 {
        let key = Note(60 + row);
        profile
            .bindings
            .learn(Bank::General, row as usize, Column::Primary, key);
        assert!(mapped_button(&profile, 0, key, Context::Menu, false).is_some());
        assert_eq!(
            mapped_button(&profile, 0, key, Context::PlayingDrums, false).is_some(),
            row < 2
        );
    }
    assert!(matches!(
        mapped_button(&profile, 0, Note(60), Context::PlayingGuitar, true),
        Some(Button::Cross)
    ));
    assert!(matches!(
        mapped_button(&profile, 0, Note(60), Context::PlayingGuitar, false),
        Some(Button::Start)
    ));
    assert!(matches!(
        mapped_button(&profile, 0, Note(61), Context::PlayingGuitar, true),
        Some(Button::Select)
    ));
}

#[test]
fn simultaneous_players_do_not_steal_notes_or_wheel_edges() {
    let mut input = MidiInput::default();
    let mut profile = Profile {
        per_channel: true,
        ..Default::default()
    };
    profile.channels[1] = Assignment::Guitar;
    profile
        .bindings
        .learn(Bank::Strings, 0, Column::Primary, Note(60));
    let mut profiles = Profiles::new();
    for key in ["left", "right"] {
        profiles.insert(key.to_owned(), profile);
        input
            .players
            .entry(key.into())
            .or_default()
            .set_context(Context::PlayingGuitar, false);
    }
    let mut send = |input: &mut MidiInput, key: &str, bytes: &[u8]| {
        let (channel, event) = decode(bytes).unwrap();
        input.message(&mut profiles, key.into(), channel, event, Instant::now());
    };
    send(&mut input, "right", &[0x91, 60, 127]);
    send(&mut input, "left", &[0xe0, 127, 127]);
    send(&mut input, "left", &[0xb0, 1, 127]);
    assert_eq!(
        input.report("left"),
        player::Report {
            buttons: 0,
            whammy: Some(0)
        }
    );
    send(&mut input, "left", &[0xe1, 127, 127]);
    send(&mut input, "left", &[0xe1, 0, 64]);
    send(&mut input, "left", &[0xe1, 127, 127]);
    send(&mut input, "left", &[0xb1, 1, 127]);
    assert_eq!(
        input.report("right"),
        player::Report {
            buttons: Button::Cross as u16,
            whammy: Some(0)
        }
    );
    for expected in [16, 0, 16, 0] {
        assert_eq!(
            input.report("left"),
            player::Report {
                buttons: expected,
                whammy: Some(255)
            }
        );
    }
    send(&mut input, "left", &[0xb1, 123, 0]);
    assert_eq!(input.report("left").whammy, Some(0));
    input.disconnect("left");
    assert_eq!(input.report("right").buttons, Button::Cross as u16);
    input
        .players
        .get_mut("right")
        .unwrap()
        .set_context(Context::Menu, false);
    assert_eq!(input.report("right"), player::Report::default());
    // Only fresh strums navigate after leaving a song. Whammy stays inactive.
    send(&mut input, "right", &[0xe1, 0, 0]);
    assert_eq!(
        input.report("right"),
        player::Report {
            buttons: Button::Down as u16,
            whammy: None
        }
    );
    send(&mut input, "right", &[0xe1, 0, 64]);
    assert_eq!(input.report("right"), player::Report::default());
}

mod drums;
mod motion;

#[test]
fn short_kick_hits_navigate_in_menus_without_pausing_the_song() {
    let mut profile = Profile {
        all: Assignment::Drums,
        ..Default::default()
    };
    profile
        .bindings
        .learn(Bank::Drums, 4, Column::Primary, Note(36));
    let mut player = Player::default();
    for (context, button) in [
        (Context::Menu, Button::Start),
        (Context::PlayingDrums, Button::LeftBumper),
    ] {
        player.set_context(context, false);
        for _ in 0..2 {
            player.apply(&profile, 9, Message::Press(Note(36), 96), Instant::now());
            player.apply(&profile, 9, Message::Release(Note(36)), Instant::now());
            assert_eq!(player.report().buttons, button as u16);
            assert_eq!(player.report().buttons, 0);
        }
    }
}
