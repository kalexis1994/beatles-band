use super::*;
use DrumSurface::*;

const MODELS: [Model; 3] = [Model::WorldTour, Model::WarriorsOfRock, Model::Xbox360];

#[test]
fn simultaneous_green_and_orange_send_one_edge_and_never_retrigger() {
    for name in [
        "world-tour",
        "gh5",
        "band-hero",
        "warriors-of-rock",
        "gh-xbox360",
    ] {
        let mut kit = Kit::parse(name).unwrap();
        for target in [None, Some(GreenTom), Some(GreenCymbal)] {
            let targets = Targets([None, None, target]);
            for key in b"RF " {
                assert!(kit.key((*key).into(), true));
                assert!(kit.key((*key).into(), false));
            }
            assert_eq!(
                kit.poll(targets),
                GreenTom.button() as u16 | Kick.button() as u16
            );
            assert_eq!(kit.poll(targets), 0);
            assert_eq!(kit.poll(targets), 0);
        }
    }
}

#[test]
fn ps3_velocity_order_and_zero_report_id_are_independent_of_encoder() {
    let mut packet = [0; 27];
    packet[0] = 0x3f;
    packet[2] = 8;
    packet[11..17].copy_from_slice(&[42, 38, 45, 48, 36, 49]);
    for model in [Model::WorldTour, Model::WarriorsOfRock] {
        let frame = model.decode(&packet).unwrap();
        assert_eq!(frame.velocities, [38, 42, 48, 49, 45, 36, 0]);
        let mut windows = [0; 28];
        windows[1..].copy_from_slice(&packet);
        assert_eq!(model.decode(&windows), Some(frame));
        windows[0] = 1;
        assert!(model.decode(&windows).is_none());
        assert!(model.decode(&packet[..26]).is_none());
    }
    packet[5] = 0x99;
    packet[19] = 100;
    packet[23] = 36;
    assert_eq!(
        Model::WorldTour.decode(&packet).unwrap().velocities[5..],
        [0, 36]
    );
    packet[16] = 128;
    assert!(Model::WorldTour.decode(&packet).is_none());
}

#[test]
fn xbox_uses_stick_bytes_and_can_tag_the_pedal_only_in_extended_reports() {
    let mut packet = [0; 18];
    packet[0] = 0x40;
    packet[1] = 0xf3;
    packet[6..12].copy_from_slice(&[21, 22, 23, 24, 25, 26]);
    packet[12..15].copy_from_slice(&[0x99, 100, 26]);
    let model = Model::Xbox360;
    assert_eq!(
        model.decode(&packet[..12]).unwrap().velocities,
        [22, 23, 24, 25, 21, 26, 0]
    );
    assert_eq!(
        model.decode(&packet).unwrap().velocities,
        [22, 23, 24, 25, 21, 0, 26]
    );
    for length in [0, 1, 11, 13, 17] {
        assert!(model.decode(&packet[..length]).is_none());
    }
    packet[0] = 0;
    assert!(model.decode(&packet).is_none());
}

#[test]
fn all_contacts_round_trip_at_minimum_and_maximum_intensity() {
    for model in MODELS {
        for (index, contact) in Contact::ALL.into_iter().enumerate() {
            for velocity in [1, 63, 96, 127] {
                let packet = emulation::Packet::encode(model, [(contact, velocity)].into_iter());
                let frame = model.decode(packet.bytes()).unwrap();
                let mut expected = [0; 7];
                expected[index] = velocity;
                assert_eq!(frame.velocities, expected);
            }
        }
    }
}

#[test]
fn no_ghost_hits_from_held_samples_face_buttons_or_truncated_packets() {
    for model in MODELS {
        let mut receiver = Receiver::default();
        let targets = Targets::default();
        let at = Instant::now();
        let pad = emulation::Packet::encode(model, [(Contact::Snare, 96)].into_iter());
        let face = emulation::Packet::encode(model, [(Contact::Snare, 0)].into_iter());
        let mut submit = |bytes: &[u8]| {
            receiver.ingest(model, bytes, targets, at);
            receiver.poll(targets)
        };
        assert_eq!(submit(face.bytes()), 0);
        assert_eq!(submit(pad.bytes()), RedPad.button() as u16);
        assert_eq!(submit(&pad.bytes()[..3]), 0);
        assert_eq!(submit(pad.bytes()), 0);
        assert_eq!(submit(face.bytes()), 0);
        assert_eq!(submit(pad.bytes()), RedPad.button() as u16);
    }
}

#[test]
fn only_green_has_two_independent_surfaces_and_wrong_hits_cannot_block_other_lanes() {
    for name in ["world-tour", "warriors-of-rock", "gh-xbox360"] {
        let mut kit = crate::virtual_drums::Kit::parse(name).unwrap();
        assert_eq!(kit.paired_lanes(), [false, false, true]);
        for index in 0..128 {
            let tom = index % 2 == 0;
            let targets = Targets([None, None, Some(if tom { GreenTom } else { GreenCymbal })]);
            let wrong = if tom { b'R' } else { b'F' };
            let correct = if tom { b'F' } else { b'R' };
            for key in [wrong, b'A', b' '] {
                assert!(kit.key(key.into(), true));
                assert!(kit.key(key.into(), false));
            }
            assert_eq!(
                kit.poll(targets),
                RedPad.button() as u16 | Kick.button() as u16
            );
            assert!(kit.key(correct.into(), true));
            assert!(kit.key(correct.into(), true));
            assert_eq!(kit.poll(targets), GreenTom.button() as u16);
            assert_eq!(kit.poll(targets), 0);
            kit.clear();
        }
    }
}

#[test]
fn all_four_lane_chords_reach_the_guest_with_either_green_target() {
    for name in ["world-tour", "warriors-of-rock", "gh-xbox360"] {
        let mut kit = Kit::parse(name).unwrap();
        for green in [GreenTom, GreenCymbal] {
            let targets = Targets([None, None, Some(green)]);
            for mask in 0..32 {
                let contacts = [RedPad, YellowTom, BlueTom, green, Kick]
                    .into_iter()
                    .enumerate()
                    .filter_map(|(index, s)| (mask & (1 << index) != 0).then_some(s));
                let expected = contacts
                    .clone()
                    .fold(0, |bits, hit| bits | hit.button() as u16);
                assert_eq!(kit.play(contacts, targets), expected);
                assert_eq!(kit.poll(targets), 0);
            }
        }
    }
}
