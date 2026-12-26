use super::*;
use std::cell::RefCell;

const PANEL: u32 = 0x100;
const CAMERA_BASE: u32 = 0x400;
const DIRECTORY: u32 = 0x800;
const TABLE: u32 = 0xb00;
const NAMES: u32 = 0xc00;
const EVENTS: u32 = 0x1000;

struct Scene {
    bytes: RefCell<Vec<u8>>,
    calls: RefCell<Vec<u32>>,
}

impl Scene {
    fn put(&self, address: u32, value: u32) {
        let offset = address as usize;
        self.bytes.borrow_mut()[offset..offset + 4].copy_from_slice(&value.to_be_bytes());
    }

    fn new() -> Self {
        let scene = Self {
            bytes: RefCell::new(vec![0; 8192]),
            calls: RefCell::default(),
        };
        for (address, value) in [
            (PANEL + 0x200, CAMERA_BASE),
            (CAMERA_BASE, CAMERA),
            (CAMERA_BASE + 0x340, CAMERA_OBJECT),
            (CAMERA_BASE + 0x34c, CAMERA_BASE + 0x340),
            (CAMERA_BASE + 0x35c, DIRECTORY),
            (DIRECTORY, BACKGROUND_DIR),
            (DIRECTORY + 0x200, CAMERA_BASE),
            (DIRECTORY + 4, TABLE),
            (DIRECTORY + 8, 8),
        ] {
            scene.put(address, value)
        }
        for index in 0..8 {
            let trigger = EVENTS + index * 256;
            let name = NAMES + index * 32;
            let slot = TABLE + (7 - index) * 8;
            scene.put(slot, name);
            scene.put(slot + 4, trigger);
            scene.put(trigger, UI_TRIGGER);
            scene.put(trigger + 12, trigger);
            scene.put(trigger + 28, DIRECTORY);
            let suffix = if index % 2 == 0 { "R" } else { "" };
            let label = format!("match_slot0{}{suffix}.trg", index / 2 + 1);
            let start = name as usize;
            scene.bytes.borrow_mut()[start..start + label.len()].copy_from_slice(label.as_bytes());
        }
        scene
    }

    fn read(&self, address: u32, out: &mut [u8]) -> bool {
        let start = address as usize;
        let bytes = self.bytes.borrow();
        let Some(src) = bytes.get(start..start + out.len()) else {
            return false;
        };
        out.copy_from_slice(src);
        true
    }
}
impl Guest for Scene {
    fn call(&self, entry: u32, args: [u64; 4]) -> Option<u32> {
        assert_eq!(entry, TRIGGER);
        let trigger = args[0] as u32;
        self.calls.borrow_mut().push(trigger);
        Some(0)
    }
    fn word(&self, address: u32) -> Option<u32> {
        word(&self.bytes.borrow(), address as usize)
    }
    fn initialize(&self, _: u32, _: &[u8]) -> bool {
        false
    }
}

#[test]
fn fourth_seat_playing_bass_uses_second_column_once_and_reverses_on_cancel() {
    let scene = Scene::new();
    let memory = Memory(&|address, out| scene.read(address, out));
    let mut lights = Lighting::bind(&memory, PANEL).unwrap();
    assert!(lights.owns(EVENTS + 7 * 256));
    assert!(!lights.owns(EVENTS + 8 * 256));
    for _ in 0..3 {
        lights
            .update(&memory, &scene, PANEL, [false, true, false, false])
            .unwrap();
    }
    assert_eq!(*scene.calls.borrow(), [EVENTS + 3 * 256]);
    lights.update(&memory, &scene, PANEL, [false; 4]).unwrap();
    assert_eq!(scene.calls.borrow().last(), Some(&(EVENTS + 2 * 256)));
}

#[test]
fn stale_trigger_or_duplicate_name_cannot_dispatch_an_animation() {
    let scene = Scene::new();
    let memory = Memory(&|address, out| scene.read(address, out));
    let mut lights = Lighting::bind(&memory, PANEL).unwrap();
    scene.put(EVENTS + 28, DIRECTORY + 1);
    assert!(lights.update(&memory, &scene, PANEL, [true; 4]).is_none());
    assert!(scene.calls.borrow().is_empty());
    scene.put(EVENTS + 28, DIRECTORY);
    scene.put(TABLE, NAMES);
    assert!(Lighting::bind(&memory, PANEL).is_none());
}
