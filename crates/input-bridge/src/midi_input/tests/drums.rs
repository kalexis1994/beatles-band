use super::*;
use crate::drum_surface::strikes::{Strike, Strikes};
use crate::drum_surface::{DrumSurface, Targets};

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
        source: 9u8,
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
        assert_eq!(
            hits.poll(0, Targets::default(), |hit| observed.push(hit)),
            expected
        );
    }
    assert_eq!(observed, [first, second]);
    hits.push(first);
    assert_eq!(hits.poll(yellow, Targets::default(), |_| {}), yellow);
    for _ in 0..2 {
        assert_eq!(hits.poll(0, Targets::default(), |_| {}), 0);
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

#[test]
fn only_independently_mapped_notes_enable_their_color() {
    let mut profile = kit();
    assert_eq!(profile.bindings.paired_drums(), [true; 3]);
    profile
        .bindings
        .learn(Bank::Drums, 5, Column::Primary, Note(42));
    profile
        .bindings
        .learn(Bank::Drums, 2, Column::Alternate, Control(21));
    assert_eq!(profile.bindings.paired_drums(), [false, false, true]);
}

#[test]
fn a_wrong_surface_never_satisfies_a_chord_or_blocks_a_correct_strike() {
    use DrumSurface::*;
    let profile = kit();
    let mut player = Player::default();
    player.set_context(Context::PlayingDrums, false);
    let targets = Targets([Some(YellowTom), Some(BlueCymbal), None]);
    let mut play = |notes: &[u8], required| {
        for &note in notes {
            player.apply(&profile, 9, Message::Press(Note(note), 95), Instant::now());
        }
        player.report_for(required).buttons
    };
    let yellow = Button::Triangle as u16;
    let blue = Button::Square as u16;
    let kick = Button::LeftBumper as u16;
    let green = Button::Cross as u16;
    assert_eq!(play(&[42, 51, 36], targets), blue | kick);
    assert_eq!(play(&[48, 49], targets), yellow | green);
    assert_eq!(play(&[], targets), 0);
    assert_eq!(play(&[42, 45], targets), 0);
    assert_eq!(play(&[42, 48, 51], targets), yellow | blue);
    assert_eq!(play(&[], targets), 0);
    assert_eq!(play(&[42, 45], Targets::default()), yellow | blue);
}
