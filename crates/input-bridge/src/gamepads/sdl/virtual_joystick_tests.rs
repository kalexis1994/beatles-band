use super::super::usb_layout::LAYOUTS;
use super::*;
use input_prompts::controls::Button;
use std::time::Instant;

struct Session;
impl Drop for Session {
    fn drop(&mut self) {
        stop()
    }
}

#[test]
fn identical_joysticks_have_separate_queues_and_reconnect_with_the_same_mapping() {
    assert!(start());
    let _session = Session;
    let first = VirtualGuitar::attach(LAYOUTS[0]).unwrap();
    let second = VirtualGuitar::attach(LAYOUTS[0]).unwrap();
    update();
    // SAFETY: the device is attached while querying its GUID.
    let guid = u128::from_be_bytes(unsafe { SDL_GetJoystickGUIDForID(first.id) }.data);
    let json = r#"[{"guid":"GUID","mapping":{
        "frets":[4,0,2,1,3],"start":5,"select":6,"strum":{"hat":0},
        "whammy":{"axis":0,"rest":0,"full":32767}
    }}]"#
        .replace("GUID", &format!("{guid:032x}"));
    let profiles = Profiles::read(json.as_bytes()).unwrap();
    assert!(!has_mapping(first.id.0, &Profiles::default()));
    let ids = connected_ids(&profiles).unwrap();
    assert_eq!(ids.iter().filter(|&&id| id == first.id.0).count(), 1);
    assert!(ids.contains(&second.id.0));
    let mut a = Controller::open(first.id.0, &profiles).unwrap();
    let mut b = Controller::open(second.id.0, &profiles).unwrap();
    assert_eq!(a.guitar_style(), Some(Style::Generic));
    learn_from_virtual_device(&first, &second);
    for action in ["green", "start", "down", "whammy"] {
        assert!(first.send(action, true));
    }
    update();
    a.sample_joystick(Instant::now());
    b.sample_joystick(Instant::now());
    assert_eq!(a.read().unwrap().buttons, 0x10);
    let chord = a.poll_guitar().unwrap();
    assert_eq!(
        chord.buttons,
        Button::Cross as u16 | Button::Start as u16 | Button::Down as u16
    );
    assert_eq!(chord.whammy, 255);
    assert_eq!(b.poll_guitar().unwrap(), Default::default());
    drop(first);
    update();
    assert!(a.read().is_none());
    let replacement = VirtualGuitar::attach(LAYOUTS[0]).unwrap();
    update();
    let mut c = Controller::open(replacement.id.0, &profiles).unwrap();
    assert_ne!(c.id, a.id);
    assert_eq!(c.identity, a.identity);
    assert_eq!(c.poll_guitar().unwrap(), Default::default());
    verify_saved_layouts();
    verify_drum_discovery();
}

// Keep all SDL fixtures in the same test to serialize subsystem teardown.
fn learn_from_virtual_device(first: &VirtualGuitar, other: &VirtualGuitar) {
    let id = first.id.0;
    let mut pads = super::super::Gamepads {
        monitor: joystick::Monitor::open(id),
        ..Default::default()
    };
    // Drive only menu ticks, with no gameplay polls or manual SDL updates.
    let mut tick = || {
        pads.sampled = None;
        pads.scanned = Some(Instant::now());
        pads.learning_progress(id).unwrap()
    };
    for action in ["green", "start", "down", "whammy"] {
        assert!(other.send(action, true));
    }
    assert_eq!(tick().step, 0);
    for action in ["green", "start", "down", "whammy"] {
        assert!(other.send(action, false));
    }
    assert!(!first.send("invalid", true));
    for action in [
        "green", "red", "yellow", "blue", "orange", "up", "down", "start", "select", "whammy",
    ] {
        for held in [true, false] {
            assert!(first.send(action, held));
            tick();
        }
    }
    let mapping = tick().mapping().unwrap();
    assert!(mapping.validate(7, 1, 1).is_ok());
    let path = tempfile::tempdir().unwrap();
    let key = joystick::guid(first.id.0);
    let profiles = Profiles::save(&path.path().join("guitars.json"), key, Some(mapping)).unwrap();
    let mut mapped = Controller::open(first.id.0, &profiles).unwrap();
    for action in ["green", "start", "down", "whammy"] {
        assert!(first.send(action, true));
    }
    update();
    mapped.sample_joystick(Instant::now());
    let chord = mapped.poll_guitar().unwrap();
    assert_eq!(
        chord.buttons,
        Button::Cross as u16 | Button::Start as u16 | Button::Down as u16
    );
    assert_eq!(chord.whammy, 255);

    for action in ["green", "start", "down", "whammy"] {
        assert!(first.send(action, false));
    }
    update();
    // Editing an existing profile must not also confirm the menu with green.
    pads.monitor = joystick::Monitor::open(id);
    pads.slots[0] = Some(mapped);
    assert!(first.send("green", true));
    pads.sampled = None;
    pads.scanned = Some(Instant::now());
    let progress = pads.learning_progress(id).unwrap();
    assert_eq!(
        progress.feedback,
        super::super::guitar_setup::Feedback::Release
    );
    assert_eq!(
        pads.slots[0].as_mut().unwrap().poll_guitar(),
        Some(Default::default())
    );
    assert!(first.send("green", false));
}

// Use the same settings file for all models, then reopen in reverse order.
fn verify_saved_layouts() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("guitars.json");
    let mut keys = std::collections::HashSet::new();
    for layout in LAYOUTS {
        let device = VirtualGuitar::attach(layout).unwrap();
        let id = device.id.0;
        let guid = joystick::guid(id);
        assert!(keys.insert(guid), "duplicate GUID for {}", layout.command);
        let mut monitor = joystick::Monitor::open(id).unwrap();
        for action in [
            "green", "red", "yellow", "blue", "orange", "up", "down", "start", "select", "whammy",
        ] {
            for held in [true, false] {
                assert!(device.send(action, held));
                update();
                assert!(monitor.sample());
            }
        }
        let learned = monitor.learner.progress.mapping().unwrap();
        Profiles::save(&path, guid, Some(learned)).unwrap();
    }
    let profiles = Profiles::read(std::fs::File::open(&path).unwrap()).unwrap();
    for layout in LAYOUTS.into_iter().rev() {
        let device = VirtualGuitar::attach(layout).unwrap();
        let mut pad = Controller::open(device.id.0, &profiles).unwrap();
        assert_eq!(pad.poll_guitar().unwrap(), Default::default());
        let mut sample = || {
            update();
            pad.sample_joystick(Instant::now());
            pad.poll_guitar().unwrap()
        };
        for (action, button) in [
            ("green", Button::Cross),
            ("red", Button::Circle),
            ("yellow", Button::Triangle),
            ("blue", Button::Square),
            ("orange", Button::LeftBumper),
            ("start", Button::Start),
            ("select", Button::Select),
        ] {
            assert!(device.send(action, true));
            assert_eq!(sample().buttons, button as u16);
            assert!(device.send(action, false));
            assert_eq!(sample(), Default::default());
        }
        for (direction, button) in [("up", Button::Up), ("down", Button::Down)] {
            assert!(device.send("green", true));
            if matches!(layout.strum, super::super::usb_layout::Strum::Axis { .. }) {
                // Just below and just above the learned midpoint, in both polarities.
                for travel in [0, 32, 127, 128, 224, 128, 127, 0] {
                    assert!(device.set_travel(direction, travel));
                    let expected = if travel >= 128 { button as u16 } else { 0 };
                    assert_eq!(sample().buttons, Button::Cross as u16 | expected);
                }
            }
            assert!(device.send(direction, true));
            for travel in (0..=255).chain((0..=255).rev()) {
                assert!(device.bend(travel));
                let input = sample();
                assert_eq!(input.buttons, Button::Cross as u16 | button as u16);
                assert!(
                    input.whammy.abs_diff(travel) <= 1,
                    "{}: {travel} -> {}",
                    layout.command,
                    input.whammy
                );
            }
            assert!(device.send(direction, false));
            assert!(device.send("green", false));
            assert_eq!(sample(), Default::default());
        }
        #[cfg(feature = "song-benchmark")]
        super::super::usb_trial::verify_sweep(device, sample);
    }
}

fn verify_drum_discovery() {
    let profiles = Profiles::default();
    for (vendor_id, product_id, kind) in [
        (0x12ba, 0x0210, SDL_JOYSTICK_TYPE_DRUM_KIT),
        (0x1bad, 0x0005, SDL_JOYSTICK_TYPE_DRUM_KIT),
        (0x1bad, 0x3110, SDL_JOYSTICK_TYPE_DRUM_KIT),
        (0x12ba, 0x0120, SDL_JOYSTICK_TYPE_GAMEPAD),
    ] {
        let descriptor = SDL_VirtualJoystickDesc {
            version: size_of::<SDL_VirtualJoystickDesc>() as u32,
            r#type: kind.0 as u16,
            vendor_id,
            product_id,
            name: c"Test drum receiver".as_ptr(),
            nbuttons: 14,
            nhats: 1,
            naxes: 6,
            ..Default::default()
        };
        // SAFETY: SDL copies the descriptor with a static name. No open
        // joystick reference or physical HID path belongs to this fixture.
        let id = unsafe { SDL_AttachVirtualJoystick(&descriptor) };
        assert_ne!(id.0, 0);
        update();
        assert!(matches!(
            instrument_hid::receiver(id),
            Some((instrument_hid::Model::Drums(_), _, _))
        ));
        let ids = connected_ids(&profiles).unwrap();
        assert_eq!(ids.iter().filter(|&&other| other == id.0).count(), 1);
        assert!(
            !joystick::candidates(&profiles)
                .iter()
                .any(|device| device.id == id.0)
        );
        // An unavailable HID path must not fall through to a second gamepad.
        assert!(Controller::open(id.0, &profiles).is_none());
        // SAFETY: detach only the ID successfully attached above.
        assert!(unsafe { SDL_DetachVirtualJoystick(id) });
        update();
        assert!(!connected_ids(&profiles).unwrap().contains(&id.0));
    }
}
