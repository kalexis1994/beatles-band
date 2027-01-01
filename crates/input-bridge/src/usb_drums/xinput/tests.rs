use super::*;
use crate::{
    drum_surface::{DrumSurface::*, Targets},
    rock_band_drums::Model as Rock,
    usb_drums::Model,
};

fn packet(buttons: u16) -> [u8; 12] {
    let mut bytes = [0; 12];
    bytes[..2].copy_from_slice(&buttons.to_le_bytes());
    bytes
}

#[test]
fn red_and_blue_invert_velocity_while_yellow_and_green_increase() {
    let mut report = packet(0);
    report[4..].copy_from_slice(&[0, 0, 255, 255, 0, 0, 255, 255]);
    assert_eq!(velocities(&report), [255; 4]);
    report[4..].copy_from_slice(&[255, 127, 0, 128, 255, 127, 0, 128]);
    assert_eq!(velocities(&report), [0; 4]);
    report[4..].copy_from_slice(&[0, 16, 0, 160, 0, 48, 0, 192]);
    assert_eq!(velocities(&report), [223, 64, 159, 128]);
}

#[test]
fn first_generation_uses_unflagged_colors_but_modern_kits_keep_face_buttons_in_menus() {
    let at = Instant::now();
    let mut first = Player::new(Model::RockBand(Some(Rock::Rb1)));
    let mut later = Player::new(Model::RockBand(Some(Rock::Rb2)));
    let targets = Targets::default();
    for (color, button) in [
        (0x1000, Button::Cross),
        (0x2000, Button::Circle),
        (0x4000, Button::Square),
        (0x8000, Button::Triangle),
    ] {
        let bytes = packet(color);
        assert!(first.push_xinput(&bytes, at));
        assert!(later.push_xinput(&bytes, at));
        assert_eq!(first.poll(targets, true), button as u16);
        assert_eq!(later.poll(targets, true), 0);
        assert_eq!(later.poll(targets, false), button as u16);
    }
    assert_eq!(first.paired_lanes(), [false; 3]);
    for (buttons, expected) in [(0x0100, true), (0x0040, false)] {
        assert!(first.push_xinput(&packet(buttons), at));
        assert_eq!(first.poll(targets, true) != 0, expected);
    }
}

#[test]
fn paired_cymbals_consume_directions_and_same_color_contacts_resolve_once() {
    for (lane, color, direction, surface) in [
        (0, 0x8000, 1, YellowCymbal),
        (1, 0x4000, 2, BlueCymbal),
        (2, 0x1000, 0, GreenCymbal),
    ] {
        let mut kit = Player::new(Model::RockBand(Some(Rock::Rb2)));
        let at = Instant::now();
        let mut targets = Targets::default();
        targets.0[lane] = Some(surface);
        assert!(kit.push_xinput(&packet(color | direction | 0x0210), at));
        assert_eq!(
            kit.paired_lanes(),
            std::array::from_fn(|index| index == lane)
        );
        assert_eq!(
            kit.poll(targets, false),
            surface.button() as u16 | Button::Start as u16
        );
        assert!(kit.push_xinput(&packet(0), at));
        assert!(kit.push_xinput(&packet(color | 0x80), at));
        assert_eq!(kit.poll(targets, true), 0);
        assert!(kit.push_xinput(&packet(0), at));
        assert!(kit.push_xinput(&packet(color | direction | 0x0280), at));
        assert_eq!(kit.poll(targets, true), surface.button() as u16);
        assert_eq!(kit.poll(targets, true), 0);
        assert_eq!(kit.poll(targets, true), 0);
    }
}

#[test]
fn rock_band_secondary_pedal_and_fast_alternating_hits_survive_sampling() {
    let mut kit = Player::new(Model::RockBand(Some(Rock::Rb2)));
    let at = Instant::now();
    for buttons in [0x8080 | 0x0040, 0, 0x8201 | 0x0100, 0] {
        assert!(kit.push_xinput(&packet(buttons), at));
    }
    let expected = Button::LeftBumper as u16 | Button::Triangle as u16;
    for surface in [YellowTom, YellowCymbal] {
        let targets = Targets([Some(surface), None, None]);
        assert_eq!(kit.poll(targets, true), expected);
        assert_eq!(kit.poll(targets, true), 0);
    }
}

#[test]
fn five_lane_marker_is_never_a_pedal_and_orange_is_distinct_from_the_green_pad() {
    let at = Instant::now();
    let mut kit = Player::new(Model::GuitarHero(Hero::Xbox360));
    let targets = Targets([None, None, Some(GreenCymbal)]);
    assert!(!kit.push_xinput(&packet(0x4000), at));
    assert!(kit.push_xinput(&packet(0x40), at));
    assert_eq!(kit.poll(targets, false), 0);
    let mut green = packet(0x1040);
    green[6] = 63;
    assert!(kit.push_xinput(&green, at));
    assert_eq!(kit.poll(targets, true), 0);
    let mut crash = packet(0x0340);
    crash[10..].copy_from_slice(&[96, 127]);
    assert!(kit.push_xinput(&crash, at));
    assert_eq!(
        kit.poll(targets, true),
        Button::Cross as u16 | Button::LeftBumper as u16
    );
    assert_eq!(kit.paired_lanes(), [false, false, true]);
    assert_eq!(kit.poll(targets, true), 0);
}

#[test]
fn navigation_remains_independent_of_the_console_button_layout() {
    let mut kit = Player::new(Model::GuitarHero(Hero::Xbox360));
    for (bit, button) in [
        (1, Button::Up),
        (2, Button::Down),
        (4, Button::Left),
        (8, Button::Right),
        (16, Button::Start),
        (32, Button::Select),
    ] {
        assert!(kit.push_xinput(&packet(0x40 | bit), Instant::now()));
        assert_eq!(kit.poll(Targets::default(), false), button as u16);
    }
}
