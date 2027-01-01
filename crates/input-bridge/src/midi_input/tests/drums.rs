use super::*;
use crate::drum_surface::DrumSurface;
use strikes::{Strike, Strikes};

fn kit() -> Profile {
    let mut profile = Profile {
        per_channel: true,
        ..Default::default()
    };
    profile.channels[9] = Assignment::Drums;
    for (row, note) in [38, 48, 45, 43, 36, 42, 51, 49].into_iter().enumerate() {
        assert!(
            profile
                .bindings
                .learn(Bank::Drums, row, Column::Primary, Note(note))
        );
    }
    profile
}

#[test]
fn classic_profiles_keep_both_columns_and_add_empty_cymbals() {
    let mut profile = kit();
    profile
        .bindings
        .learn(Bank::Drums, 1, Column::Alternate, Note(46));
    for strings in [8, 9] {
        let mut saved = serde_json::to_value(profile).unwrap();
        saved["bindings"]["drums"]
            .as_array_mut()
            .unwrap()
            .truncate(5);
        saved["bindings"]["strings"]
            .as_array_mut()
            .unwrap()
            .truncate(strings);
        let restored: Profile = serde_json::from_value(saved).unwrap();
        let rows = restored.bindings.rows(Bank::Drums);
        assert_eq!(&rows[..5], &profile.bindings.rows(Bank::Drums)[..5]);
        assert_eq!(&rows[5..], &[[None; 2]; 3]);
    }
    let mut saved = serde_json::to_value(profile).unwrap();
    assert_eq!(
        serde_json::from_value::<Profile>(saved.clone()).unwrap(),
        profile
    );
    saved["bindings"]["drums"]
        .as_array_mut()
        .unwrap()
        .truncate(7);
    assert!(serde_json::from_value::<Profile>(saved).is_err());
}

#[test]
fn same_lane_retains_each_surface_intensity_time_and_release() {
    let mut hits = Strikes::default();
    let at = Instant::now();
    let first = Strike {
        surface: DrumSurface::YellowTom,
        channel: 9,
        velocity: 1,
        at,
    };
    let second = Strike {
        surface: DrumSurface::YellowCymbal,
        velocity: 127,
        at: at + std::time::Duration::from_millis(3),
        ..first
    };
    let mut observed = Vec::new();
    hits.push(first);
    hits.push(second);
    let yellow = Button::Triangle as u16;
    for expected in [yellow, 0, yellow, 0] {
        assert_eq!(hits.poll(0, |hit| observed.push(hit)), expected);
    }
    assert_eq!(observed, [first, second]);
    hits.push(first);
    assert_eq!(hits.poll(yellow, |_| {}), yellow);
    for _ in 0..2 {
        assert_eq!(hits.poll(0, |_| {}), 0);
    }
}

#[test]
fn simultaneous_hits_and_fast_rolls_work_without_note_off() {
    let mut input = MidiInput::default();
    let mut profile = kit();
    profile
        .bindings
        .learn(Bank::Drums, 5, Column::Alternate, Note(46));
    let mut profiles = Profiles::from([("kit".into(), profile)]);
    input
        .players
        .entry("kit".into())
        .or_default()
        .set_context(Context::PlayingDrums, false);
    let mut send = |input: &mut MidiInput, bytes: [u8; 3]| {
        let (channel, message) = decode(&bytes).unwrap();
        input.message(
            &mut profiles,
            "kit".into(),
            channel,
            message,
            Instant::now(),
        );
    };
    send(&mut input, [0x98, 38, 100]);
    send(&mut input, [0x99, 38, 0]);
    for note in [36, 46, 51, 49, 46, 46] {
        send(&mut input, [0x99, note, 84]);
    }
    let yellow = Button::Triangle as u16;
    let chord = yellow | Button::LeftBumper as u16 | Button::Square as u16 | Button::Cross as u16;
    for expected in [chord, 0, yellow, 0, yellow, 0] {
        assert_eq!(input.report("kit").buttons, expected);
    }
    for note in [38, 42, 36] {
        send(&mut input, [0x99, note, 127]);
    }
    send(&mut input, [0xb9, 123, 0]);
    assert_eq!(input.report("kit").buttons, 0);
    send(&mut input, [0x99, 42, 90]);
    input
        .players
        .get_mut("kit")
        .unwrap()
        .set_context(Context::Menu, false);
    assert_eq!(input.report("kit").buttons, 0);
}
