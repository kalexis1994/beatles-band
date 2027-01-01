use super::*;
use crate::drum_surface::DrumSurface::*;

fn packet(colors: u8, flags: u8) -> [u8; 27] {
    let mut bytes = [0; 27];
    bytes[..3].copy_from_slice(&[colors, flags, 8]);
    bytes
}

#[test]
fn allowlist_separates_revisions_from_guitars_and_other_interfaces() {
    for (vendor, product, revision, expected) in [
        (0x12ba, 0x0210, 0x1000, Model::RockBand(Some(Rock::Rb1))),
        (0x12ba, 0x0210, 0x0200, Model::RockBand(Some(Rock::Rb2))),
        (0x12ba, 0x0210, 0, Model::RockBand(None)),
        (0x1bad, 0x0005, 0, Model::RockBand(Some(Rock::Rb1))),
        (0x1bad, 0x3110, 0, Model::RockBand(Some(Rock::Rb2))),
        (0x12ba, 0x0120, 0x0108, Model::GuitarHero(Hero::WorldTour)),
        (0x12ba, 0x0120, 5, Model::GuitarHero(Hero::WarriorsOfRock)),
    ] {
        assert_eq!(Model::identify(vendor, product, revision), Some(expected));
        assert!(crate::guitar::Model::identify(vendor, product, revision).is_none());
    }
    for (vendor, product) in [(0x12ba, 0x0200), (0x1bad, 0x3010), (0x9999, 0x0120), (0, 0)] {
        assert!(Model::identify(vendor, product, 0).is_none());
    }
}

#[test]
fn only_observed_cymbals_pair_and_flagless_tails_do_not_score() {
    let mut kit = Player::new(Model::RockBand(None));
    let at = Instant::now();
    assert_eq!(kit.paired_lanes(), [false; 3]);
    assert!(kit.push(&packet(4, 0), at));
    assert_eq!(kit.poll(Targets::default(), true), Button::Circle as u16);
    let mut cymbal = packet(8, 8);
    cymbal[2] = 0;
    assert!(kit.push(&cymbal, at));
    assert_eq!(kit.poll(Targets::default(), false), Button::Triangle as u16);
    assert_eq!(kit.paired_lanes(), [true, false, false]);
    assert!(kit.push(&packet(8, 0), at));
    assert_eq!(kit.poll(Targets::default(), true), 0);
    assert!(kit.push(&packet(2, 8), at));
    assert_eq!(kit.paired_lanes(), [true, false, true]);
    assert_eq!(
        Player::new(Model::RockBand(None)).paired_lanes(),
        [false; 3]
    );
}

#[test]
fn fresh_poll_resolves_simultaneous_contacts_and_preserves_rapid_releases() {
    let mut kit = Player::new(Model::RockBand(Some(Rock::Rb2)));
    let at = Instant::now();
    let target = Targets([None, None, Some(GreenCymbal)]);
    for _ in 0..2 {
        for _ in 0..40 {
            assert!(kit.push(&packet(2, 12), at));
        }
        assert!(kit.push(&packet(0, 0), at));
    }
    for _ in 0..2 {
        assert_eq!(kit.poll(target, true), Button::Cross as u16);
        assert_eq!(kit.poll(target, true), 0);
    }
    assert_eq!(kit.poll(target, true), 0);
}

#[test]
fn five_lane_receiver_separates_controls_and_impacts_across_pause() {
    let mut kit = Player::new(Model::GuitarHero(Hero::WorldTour));
    let at = Instant::now();
    let target = Targets([None, None, Some(GreenCymbal)]);
    assert_eq!(kit.paired_lanes(), [false, false, true]);
    let mut crash = packet(32, 0);
    crash[16] = 127;
    assert!(kit.push(&packet(2, 2), at));
    assert!(kit.push(&packet(0, 0), at));
    assert!(kit.start());
    assert_eq!(
        kit.poll(target, false),
        Button::Cross as u16 | Button::Start as u16
    );
    assert!(!kit.start());
    assert!(kit.push(&packet(2, 0), at));
    assert_eq!(kit.poll(target, true), 0);
    let mut tom = packet(2, 0);
    tom[13] = 80;
    assert!(kit.push(&tom, at));
    assert_eq!(kit.poll(target, true), 0);
    assert!(kit.push(&crash, at));
    assert_eq!(kit.poll(target, true), Button::Cross as u16);
    assert!(kit.push(&packet(0, 0), at));
    assert!(kit.push(&crash, at));
    assert_eq!(kit.poll(target, false), Button::Cross as u16);
    assert!(kit.push(&crash, at));
    assert_eq!(kit.poll(target, true), 0);
}

#[test]
fn malformed_packets_do_not_change_held_contacts_or_promote_the_kit() {
    let mut kit = Player::new(Model::RockBand(None));
    let mut bytes = [0; 28];
    bytes[1..].copy_from_slice(&packet(4, 2));
    let at = Instant::now();
    assert!(kit.push(&bytes, at));
    bytes[0] = 1;
    assert!(!kit.push(&bytes, at));
    let mut broken = packet(1, 8);
    broken[2] = 254;
    assert!(!kit.push(&broken, at));
    assert!(!kit.push(&broken[..26], at));
    assert_eq!(kit.paired_lanes(), [false; 3]);
    assert!(kit.start());
    assert_eq!(
        kit.poll(Targets::default(), true),
        Button::Circle as u16 | Button::Start as u16
    );
}
