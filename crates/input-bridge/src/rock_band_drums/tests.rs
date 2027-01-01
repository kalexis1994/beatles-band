use super::*;
use DrumSurface::*;
use input_prompts::controls::Button;

fn raw(first: u8, flags: u8, direction: u8) -> [u8; 27] {
    let mut packet = [0; 27];
    packet[..3].copy_from_slice(&[first, flags, direction]);
    packet
}

#[test]
fn raw_reports_require_the_right_length_hat_and_windows_prefix() {
    let mut report = [0; 28];
    report[1..].copy_from_slice(&raw(0x18, 0x0a, 0));
    let parsed = Model::Pro.decode(&report).unwrap();
    assert_eq!((parsed.pads, parsed.cymbals, parsed.pedals), (0, 8, 1));
    assert_eq!(parsed.navigation, Button::Start as u16);
    report[0] = 1;
    assert!(Model::Pro.decode(&report).is_none());
    assert!(Model::Pro.decode(&report[2..]).is_none());
    assert!(Model::Pro.decode(&raw(0, 0, 9)).is_none());
    assert_eq!(
        Model::Rb2.decode(&raw(0, 1, 4)).unwrap().navigation,
        Button::Down as u16 | Button::Select as u16
    );
}

#[test]
fn rb1_has_no_flags_or_velocity_and_later_kits_ignore_unflagged_release_tails() {
    let report = raw(0x3f, 0, 8);
    let first = Model::Rb1.decode(&report).unwrap();
    assert_eq!((first.pads, first.pedals), (15, 1));
    assert_eq!(first.pad_velocity, [None; 4]);
    let later = Model::Rb2.decode(&report).unwrap();
    assert_eq!((later.pads, later.pedals), (0, 3));
    let mut packet = raw(15, 4, 8);
    packet[11..15].copy_from_slice(&[0, 255, 40, 111]);
    assert_eq!(
        Model::Rb2.decode(&packet).unwrap().pad_velocity,
        [Some(0), Some(255), Some(144), Some(215)]
    );
}

#[test]
fn mixed_hits_borrow_the_hat_and_shared_colors_borrow_red_pressure() {
    for (buttons, hat, pad, cymbal) in [(9, 0, 1, 8), (3, 4, 2, 1), (10, 8, 8, 2)] {
        let frame = Model::Pro.decode(&raw(buttons, 12, hat)).unwrap();
        assert_eq!(
            (frame.pads, frame.cymbals, frame.navigation),
            (pad, cymbal, 0)
        );
    }
    let mut both = raw(8, 12, 0);
    both[11] = 50;
    both[12] = 90;
    let frame = Model::Pro.decode(&both).unwrap();
    assert_eq!((frame.pads, frame.cymbals), (8, 8));
    assert_eq!(frame.pad_velocity[1], Some(205));
    assert_eq!(frame.cymbal_velocity[0], Some(165));
    assert_eq!(frame.pad_velocity[0], None);
}

#[test]
fn every_two_hand_combination_survives_a_kick_and_round_trip() {
    let hands = [
        RedPad,
        YellowTom,
        BlueTom,
        GreenTom,
        YellowCymbal,
        BlueCymbal,
        GreenCymbal,
    ];
    for (i, &first) in hands.iter().enumerate() {
        for &second in &hands[i + 1..] {
            let mut contacts = Contacts::default();
            contacts.hit(first, 120);
            contacts.hit(second, 239);
            contacts.hit(Kick, 255);
            let packet = contacts.packet(Model::Pro);
            let frame = Model::Pro.decode(&packet).unwrap();
            assert_eq!(frame.pads.count_ones() + frame.cymbals.count_ones(), 2);
            assert_eq!(frame.pedals, 1);
            let mut kit = Kit::new(Model::Pro);
            let buttons = kit.submit(contacts, Targets::default());
            assert_eq!(
                buttons,
                first.button() as u16 | second.button() as u16 | Kick.button() as u16
            );
            assert_eq!(kit.poll(Targets::default()), 0);
            assert_eq!(kit.poll(Targets::default()), 0);
        }
    }
}

#[test]
fn held_packets_and_two_pedals_have_independent_edges() {
    let mut receiver = Receiver::default();
    let at = Instant::now();
    let targets = Targets::default();
    let mut feed = |first| {
        receiver
            .ingest(Model::Pro, &raw(first, 0, 8), targets, at)
            .unwrap();
        receiver.poll(targets)
    };
    let kick = Kick.button() as u16;
    assert_eq!(
        [feed(16), feed(16), feed(48), feed(32), feed(0), feed(48)],
        [kick, 0, kick, 0, 0, kick]
    );
}

#[test]
fn manual_keys_coalesce_taps_reject_the_wrong_surface_and_reset_on_focus_loss() {
    let mut kit = Kit::new(Model::Pro);
    let targets = Targets([Some(YellowCymbal), None, None]);
    let mut tap = |key: u8| {
        assert!(kit.key(key.into(), true));
        assert!(kit.key(key.into(), true));
        assert!(kit.key(key.into(), false));
    };
    tap(b'S');
    tap(b'A');
    tap(b'B');
    tap(b'S');
    assert_eq!(
        kit.poll(targets),
        RedPad.button() as u16 | Kick.button() as u16
    );
    assert_eq!(kit.poll(targets), 0);
    assert!(kit.key(b'W'.into(), true));
    assert_eq!(kit.poll(targets), YellowCymbal.button() as u16);
    assert!(kit.key(b'A'.into(), true));
    kit.clear();
    assert_eq!(kit.poll(targets), 0);
    assert!(kit.key(b'W'.into(), true));
    assert_eq!(kit.poll(targets), YellowCymbal.button() as u16);
    assert!(!Kit::new(Model::Rb1).key(b'B'.into(), true));
    assert!(!Kit::new(Model::Rb2).key(b'W'.into(), true));
    assert_eq!(Model::parse("unknown"), None);
}

#[test]
fn classic_kit_packets_are_distinct_from_pro_on_the_same_chart_lane() {
    let mut contacts = Contacts::default();
    contacts.hit(YellowCymbal, 116);
    contacts.hit(Kick, 255);
    for (model, flags, hat, pressure) in [
        (Model::Rb1, 0, 8, 0),
        (Model::Rb2, 4, 8, 139),
        (Model::Pro, 8, 0, 139),
    ] {
        let packet = contacts.packet(model);
        assert_eq!(&packet[..3], &[24, flags, hat]);
        assert_eq!(packet[11], pressure);
    }
}

#[cfg(windows)]
#[test]
fn desktop_switches_only_during_drum_gameplay_and_clears_on_pause() {
    use crate::desktop::Context;
    let mut input = crate::Input {
        virtual_drums: crate::virtual_drums::Kit::parse("pro"),
        ..Default::default()
    };
    input.set_context(Context::SelectingRole);
    input.key(b'W'.into(), true);
    assert_eq!(input.drum_buttons(), 0);
    input.set_context(Context::PlayingDrums);
    assert!(input.key(b'W'.into(), true));
    input.drums.targets[0].0[0] = Some(YellowTom);
    assert_eq!(input.drum_buttons(), 0);
    assert!(input.key(b'W'.into(), false));
    input.drums.targets[0].0[0] = Some(YellowCymbal);
    assert!(input.key(b'W'.into(), true));
    assert_eq!(input.drum_buttons(), Button::Triangle as u16);
    assert!(input.key(b'F'.into(), true));
    input.set_context(Context::Menu);
    input.set_context(Context::PlayingDrums);
    assert_eq!(input.drum_buttons(), 0);
}

#[test]
fn rapid_alternation_preserves_the_correct_surface_and_never_leaks_the_hat() {
    let mut kit = Kit::new(Model::Pro);
    let neutral = Targets::default();
    for (lane, pair) in DrumSurface::PAIRED.into_iter().enumerate() {
        for index in 0..128 {
            let mut targets = neutral;
            let expected = pair[index % 2];
            targets.0[lane] = Some(expected);
            let mut wrong = Contacts::default();
            wrong.hit(pair[1 - index % 2], 235);
            assert_eq!(kit.submit(wrong, targets), 0);
            let mut chord = Contacts::default();
            chord.hit(expected, 96);
            chord.hit(Kick, 255);
            chord.hit(RedPad, 174);
            let buttons = expected.button() as u16 | Kick.button() as u16 | RedPad.button() as u16;
            assert_eq!(kit.submit(chord, targets), buttons);
            assert_eq!(kit.poll(neutral), 0);
        }
    }
}

#[test]
fn a_shared_lane_chord_yields_one_edge_for_either_target() {
    for (lane, pair) in DrumSurface::PAIRED.into_iter().enumerate() {
        let mut kit = Kit::new(Model::Pro);
        for expected in pair {
            let mut targets = Targets::default();
            targets.0[lane] = Some(expected);
            let mut both = Contacts::default();
            both.hit(pair[0], 124);
            both.hit(pair[1], 98);
            assert_eq!(kit.submit(both, targets), expected.button() as u16);
            assert_eq!(kit.poll(targets), 0);
            assert_eq!(kit.poll(targets), 0);
        }
    }
}

#[test]
fn a_truncated_report_cannot_release_a_held_contact() {
    let mut receiver = Receiver::default();
    let at = Instant::now();
    let neutral = Targets::default();
    let held = raw(8, 8, 0);
    assert_eq!(receiver.ingest(Model::Pro, &held, neutral, at), Some(0));
    assert_eq!(receiver.poll(neutral), YellowCymbal.button() as u16);
    assert_eq!(receiver.ingest(Model::Pro, &held[..3], neutral, at), None);
    assert_eq!(receiver.poll(neutral), 0);
    assert_eq!(receiver.ingest(Model::Pro, &held, neutral, at), Some(0));
    assert_eq!(receiver.poll(neutral), 0);
}
