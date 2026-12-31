use super::*;
use input_prompts::controls::Button;
use std::time::Instant;

struct Session;
impl Drop for Session {
    fn drop(&mut self) {
        stop()
    }
}

struct VirtualGuitar(SDL_JoystickID);
impl VirtualGuitar {
    fn attach() -> Self {
        let desc = SDL_VirtualJoystickDesc {
            version: size_of::<SDL_VirtualJoystickDesc>() as u32,
            r#type: SDL_JOYSTICK_TYPE_GUITAR.0 as u16,
            vendor_id: 0xfeed,
            product_id: 0x5522,
            nbuttons: 7,
            nhats: 1,
            naxes: 1,
            ..Default::default()
        };
        // SAFETY: the descriptor contains no callbacks or borrowed pointers.
        let id = unsafe { SDL_AttachVirtualJoystick(&desc) };
        assert_ne!(id.0, 0);
        Self(id)
    }

    fn play(&self) {
        // SAFETY: the test owns an open controller for this virtual ID.
        unsafe {
            let joystick = SDL_GetJoystickFromID(self.0);
            assert!(!joystick.is_null());
            assert!(SDL_SetJoystickVirtualButton(joystick, 4, true));
            assert!(SDL_SetJoystickVirtualButton(joystick, 5, true));
            assert!(SDL_SetJoystickVirtualHat(joystick, 0, SDL_HAT_DOWN));
            assert!(SDL_SetJoystickVirtualAxis(joystick, 0, i16::MAX));
        }
    }
}

impl Drop for VirtualGuitar {
    fn drop(&mut self) {
        // SAFETY: release only the instance created by this fixture.
        unsafe {
            SDL_DetachVirtualJoystick(self.0);
        }
    }
}

#[test]
fn identical_joysticks_have_separate_queues_and_reconnect_with_the_same_mapping() {
    assert!(start());
    let _session = Session;
    let first = VirtualGuitar::attach();
    let second = VirtualGuitar::attach();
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
    first.play();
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
    let replacement = VirtualGuitar::attach();
    update();
    let mut c = Controller::open(replacement.0.0, &profiles).unwrap();
    assert_ne!(c.id, a.id);
    assert_eq!(c.identity, a.identity);
    assert_eq!(c.poll_guitar().unwrap(), Default::default());
}

// Keep all SDL fixtures in the same test to serialize subsystem teardown.
fn learn_from_virtual_device(first: &VirtualGuitar, other: &VirtualGuitar) {
    let mut monitor = joystick::Monitor::open(first.0.0).unwrap();
    other.play();
    update();
    assert!(monitor.sample());
    assert_eq!(monitor.learner.progress.step, 0);
    // SAFETY: the fixture owns these open virtual instances until test teardown.
    unsafe {
        let second = SDL_GetJoystickFromID(other.0);
        assert!(SDL_SetJoystickVirtualButton(second, 4, false));
        assert!(SDL_SetJoystickVirtualButton(second, 5, false));
        assert!(SDL_SetJoystickVirtualHat(second, 0, 0));
        assert!(SDL_SetJoystickVirtualAxis(second, 0, 0));
        let pad = SDL_GetJoystickFromID(first.0);
        assert!(!pad.is_null());
        for button in [4, 0, 2, 1, 3] {
            for held in [true, false] {
                assert!(SDL_SetJoystickVirtualButton(pad, button, held));
                update();
                assert!(monitor.sample());
            }
        }
        for hat in [SDL_HAT_UP, 0, SDL_HAT_DOWN, 0] {
            assert!(SDL_SetJoystickVirtualHat(pad, 0, hat));
            update();
            assert!(monitor.sample());
        }
        monitor.learner.skip(7);
        monitor.learner.skip(8);
        for axis in [i16::MAX, 0] {
            assert!(SDL_SetJoystickVirtualAxis(pad, 0, axis));
            update();
            assert!(monitor.sample());
        }
    }
    let mapping = monitor.learner.progress.mapping().unwrap();
    assert!(mapping.validate(7, 1, 1).is_ok());
    let path = tempfile::tempdir().unwrap();
    let key = joystick::guid(first.0.0);
    let profiles = Profiles::save(&path.path().join("guitars.json"), key, Some(mapping)).unwrap();
    let mut mapped = Controller::open(first.0.0, &profiles).unwrap();
    first.play();
    update();
    mapped.sample_joystick(Instant::now());
    let chord = mapped.poll_guitar().unwrap();
    assert_eq!(chord.buttons, Button::Cross as u16 | Button::Down as u16);
    assert_eq!(chord.whammy, 255);
}
