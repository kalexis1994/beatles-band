use super::*;
use crate::drum_surface::Targets;
use input_prompts::controls::Button;

fn drum_capabilities() -> XINPUT_CAPABILITIES {
    XINPUT_CAPABILITIES {
        Type: XINPUT_DEVTYPE_GAMEPAD,
        SubType: XINPUT_DEVSUBTYPE_DRUM_KIT,
        ..Default::default()
    }
}

#[test]
fn only_exact_sdl_paths_can_reserve_one_of_four_xinput_users() {
    for index in 0..4 {
        let path = format!("XInput#{index}");
        assert_eq!(Slot::from_path(path.as_bytes()), Some(Slot(index)));
    }
    for invalid in [
        "",
        "XInput#",
        "XInput#00",
        "XInput#4",
        "XInput#-1",
        "XInput#1a",
        "HID#XInput#2",
    ] {
        assert_eq!(Slot::from_path(invalid.as_bytes()), None);
    }
}

#[test]
fn gamepads_and_guitars_never_qualify_even_with_force_feedback() {
    let mut caps = drum_capabilities();
    caps.Flags = XINPUT_CAPS_FFB_SUPPORTED;
    for kind in [XINPUT_DEVSUBTYPE_GAMEPAD, XINPUT_DEVSUBTYPE_GUITAR, 0, 255] {
        caps.SubType = kind;
        assert_eq!(identify(&caps), None);
    }
    caps.SubType = XINPUT_DEVSUBTYPE_DRUM_KIT;
    caps.Type = 0;
    assert_eq!(identify(&caps), None);
}

#[test]
fn subtype_eight_uses_capability_masks_instead_of_current_stick_values() {
    let mut caps = drum_capabilities();
    caps.Flags = XINPUT_CAPS_WIRELESS;
    caps.Gamepad.wButtons = u16::MAX;
    assert_eq!(identify(&caps), Some(Model::RockBand(Some(Rock::Rb1))));
    caps.Gamepad.sThumbLX = 0x1430;
    caps.Gamepad.sThumbLY = 0x0805;
    assert_eq!(identify(&caps), Some(Model::GuitarHero(Hero::Xbox360)));
    caps.Gamepad = XINPUT_GAMEPAD {
        bRightTrigger: 255,
        ..Default::default()
    };
    assert_eq!(identify(&caps), Some(Model::GuitarHero(Hero::Xbox360)));
    caps.Flags |= XINPUT_CAPS_FFB_SUPPORTED;
    assert_eq!(identify(&caps), Some(Model::RockBand(Some(Rock::Rb2))));
}

#[test]
fn packed_velocities_and_wrapping_sequences_preserve_independent_player_state() {
    let mut kit = Player::new(Model::GuitarHero(Hero::Xbox360));
    let mut sampler = Sampler::default();
    let at = Instant::now();
    let mut state = XINPUT_STATE {
        dwPacketNumber: u32::MAX,
        ..Default::default()
    };
    assert!(!sampler.accept(&mut kit, state, at));
    state.Gamepad = XINPUT_GAMEPAD {
        wButtons: 0xf340,
        sThumbLY: i16::from_le_bytes([21, 31]),
        sThumbRX: i16::from_le_bytes([41, 51]),
        sThumbRY: i16::from_le_bytes([61, 71]),
        ..Default::default()
    };
    assert!(sampler.accept(&mut kit, state, at));
    let chord = Button::Cross as u16
        | Button::Circle as u16
        | Button::Triangle as u16
        | Button::Square as u16
        | Button::LeftBumper as u16;
    assert_eq!(kit.poll(Targets::default(), true), chord);
    let mut other = Player::new(Model::RockBand(Some(Rock::Rb2)));
    let mut other_sampler = Sampler::default();
    state.Gamepad = XINPUT_GAMEPAD {
        wButtons: 0x8201,
        ..Default::default()
    };
    assert!(other_sampler.accept(&mut other, state, at));
    assert_eq!(other.paired_lanes(), [true, false, false]);
    assert_eq!(kit.paired_lanes(), [false, false, true]);
    assert_eq!(
        other.poll(Targets::default(), true),
        Button::Triangle as u16
    );
    // A repeated packet must not accidentally release the previous chord.
    assert!(sampler.accept(&mut kit, state, at));
    assert_eq!(kit.poll(Targets::default(), true), 0);
    state.dwPacketNumber = 0;
    state.Gamepad.wButtons = 0x50;
    assert!(sampler.accept(&mut kit, state, at));
    assert!(kit.start());
    assert_eq!(kit.poll(Targets::default(), true), Button::Start as u16);
}
