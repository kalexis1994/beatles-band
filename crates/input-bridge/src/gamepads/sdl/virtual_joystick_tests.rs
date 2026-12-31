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
    let first = VirtualGuitar::attach().unwrap();
    let second = VirtualGuitar::attach().unwrap();
    update();
    // SAFETY: the device is attached while querying its GUID.
    let guid = u128::from_be_bytes(unsafe { SDL_GetJoystickGUIDForID(first.0) }.data);
    let json = r#"[{"guid":"GUID","mapping":{
        "frets":[4,0,2,1,3],"start":5,"select":6,"strum":{"hat":0},
        "whammy":{"axis":0,"rest":0,"full":32767}
    }}]"#
        .replace("GUID", &format!("{guid:032x}"));
    let profiles = Profiles::read(json.as_bytes()).unwrap();
    assert!(!has_mapping(first.0.0, &Profiles::default()));
    let ids = connected_ids(&profiles).unwrap();
    assert_eq!(ids.iter().filter(|&&id| id == first.0.0).count(), 1);
    assert!(ids.contains(&second.0.0));
    let mut a = Controller::open(first.0.0, &profiles).unwrap();
    let mut b = Controller::open(second.0.0, &profiles).unwrap();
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
    let replacement = VirtualGuitar::attach().unwrap();
    update();
    let mut c = Controller::open(replacement.0.0, &profiles).unwrap();
    assert_ne!(c.id, a.id);
    assert_eq!(c.identity, a.identity);
    assert_eq!(c.poll_guitar().unwrap(), Default::default());
}

// Keep all SDL fixtures in the same test to serialize subsystem teardown.
fn learn_from_virtual_device(first: &VirtualGuitar, other: &VirtualGuitar) {
    let id = first.0.0;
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
    let key = joystick::guid(first.0.0);
    let profiles = Profiles::save(&path.path().join("guitars.json"), key, Some(mapping)).unwrap();
    let mut mapped = Controller::open(first.0.0, &profiles).unwrap();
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
