use super::*;
use std::cell::{Cell, RefCell};

const PANEL: u32 = 0x100;
const CAMERA_BASE: u32 = 0x400;
const DIRECTORY: u32 = 0x800;
const TABLE: u32 = 0xb00;
const NAMES: u32 = 0xc00;
const EVENTS: u32 = 0x1000;
const CURVES: u32 = 0x2000;
const MESSAGE: u32 = 0x3000;

struct Scene {
    bytes: RefCell<Vec<u8>>,
    calls: RefCell<Vec<u32>>,
    stopped: RefCell<Vec<u32>>,
    reject: Cell<Option<u32>>,
}

impl Scene {
    fn put(&self, address: u32, value: u32) {
        let offset = address as usize;
        self.bytes.borrow_mut()[offset..offset + 4].copy_from_slice(&value.to_be_bytes());
    }

    fn new() -> Self {
        let scene = Self {
            bytes: RefCell::new(vec![0; 16384]),
            calls: RefCell::default(),
            stopped: RefCell::default(),
            reject: Cell::default(),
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
            scene.put(trigger + 24, name);
            scene.put(trigger + 28, DIRECTORY);
            let suffix = if index % 2 == 0 { "R" } else { "" };
            let label = format!("match_slot0{}{suffix}.trg", index / 2 + 1);
            let node = trigger + 0x80;
            let curve = CURVES + index * 256;
            let curve_name = curve + 0x80;
            for (address, value) in [
                (trigger + 0x28, node),
                (trigger + 0x2c, node),
                (node, trigger + 0x28),
                (node + 4, trigger + 0x28),
                (node + 8, 0x00af_6a18),
                (node + 12, trigger),
                (node + 16, curve),
                (curve, 0x00af_f414),
                (curve + 0x1c, 0x00af_f4b8),
                (curve + 0x28, curve + 0x1c),
                (curve + 0x34, curve_name),
                (curve + 0x38, DIRECTORY),
            ] {
                scene.put(address, value);
            }
            let animation = format!("match_curves{}{suffix}.anim", index / 2 + 1);
            let start = curve_name as usize;
            scene.bytes.borrow_mut()[start..start + animation.len()]
                .copy_from_slice(animation.as_bytes());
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
        if entry == STOP_ANIMATION {
            self.stopped.borrow_mut().push(args[0] as u32);
            return Some(0);
        }
        assert_eq!(entry, TRIGGER);
        let trigger = args[0] as u32;
        if self.reject.get() == Some(trigger) {
            return None;
        }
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
fn local_seat_cannot_light_the_wrong_column_before_a_returning_panel_binds() {
    use super::super::{ACTIVE, owns_trigger};
    let scene = Scene::new();
    let memory = Memory(&|address, out| scene.read(address, out));
    let seat_zero = EVENTS + 256;
    assert!(!owns_trigger(&memory, seat_zero));
    ACTIVE.with(|state| {
        state.local_quickplay.set(true);
        assert!(state.scene.borrow().is_none());
        assert!(owns_trigger(&memory, seat_zero));
        assert!(owns_trigger(&memory, EVENTS));
        // A stale owner must never acquire the replacement panel's effects.
        scene.put(seat_zero + 28, DIRECTORY + 4);
        assert!(!owns_trigger(&memory, seat_zero));
        scene.put(seat_zero + 28, DIRECTORY);
        scene.put(CURVES + 0x38, 0);
        assert!(!owns_trigger(&memory, seat_zero));
        state.local_quickplay.set(false);
    });
}

#[test]
fn fourth_seat_playing_bass_uses_first_column_once_and_reverses_on_cancel() {
    let scene = Scene::new();
    let memory = Memory(&|address, out| scene.read(address, out));
    let dispatch = Dispatch::default();
    let mut lights = None;
    for _ in 0..3 {
        Lighting::synchronize(
            &mut lights,
            &dispatch,
            &memory,
            &scene,
            PANEL,
            [true, false, false, false],
        )
        .unwrap();
    }
    assert_eq!(*scene.calls.borrow(), [EVENTS + 256]);
    assert!(dispatch.suppress(EVENTS + 7 * 256));
    assert!(!dispatch.suppress(EVENTS + 8 * 256));
    Lighting::synchronize(&mut lights, &dispatch, &memory, &scene, PANEL, [false; 4]).unwrap();
    assert_eq!(scene.calls.borrow().last(), Some(&EVENTS));
}

#[test]
fn stale_trigger_or_duplicate_name_cannot_dispatch_an_animation() {
    let scene = Scene::new();
    let memory = Memory(&|address, out| scene.read(address, out));
    let dispatch = Dispatch::default();
    let mut lights = Lighting::bind(&memory, PANEL);
    scene.put(EVENTS + 28, DIRECTORY + 1);
    assert!(
        Lighting::synchronize(&mut lights, &dispatch, &memory, &scene, PANEL, [true; 4]).is_none()
    );
    assert!(scene.calls.borrow().is_empty());
    scene.put(EVENTS + 28, DIRECTORY);
    scene.put(TABLE, NAMES);
    assert!(Lighting::bind(&memory, PANEL).is_none());
}

#[test]
fn failed_animation_retries_only_the_pending_role_and_retains_the_seat_filter() {
    let scene = Scene::new();
    let memory = Memory(&|address, out| scene.read(address, out));
    let dispatch = Dispatch::default();
    let mut lights = None;
    let active = [true, false, false, true];
    let bass = EVENTS + 256;
    let guitar = EVENTS + 7 * 256;
    scene.reject.set(Some(guitar));
    assert!(
        Lighting::synchronize(&mut lights, &dispatch, &memory, &scene, PANEL, active).is_none()
    );
    assert!(dispatch.suppress(guitar));
    assert!(dispatch.suppress(EVENTS + 2 * 256));
    scene.reject.set(None);
    Lighting::synchronize(&mut lights, &dispatch, &memory, &scene, PANEL, active).unwrap();
    assert_eq!(*scene.calls.borrow(), [bass, guitar]);
    lights
        .as_mut()
        .unwrap()
        .release(&dispatch, &memory, &scene, PANEL);
    assert_eq!(
        *scene.calls.borrow(),
        [bass, guitar, EVENTS, EVENTS + 6 * 256]
    );
}

#[test]
fn cancellation_survives_a_temporarily_missing_camera() {
    let scene = Scene::new();
    let memory = Memory(&|address, out| scene.read(address, out));
    let dispatch = Dispatch::default();
    let mut lights = None;
    Lighting::synchronize(
        &mut lights,
        &dispatch,
        &memory,
        &scene,
        PANEL,
        [false, true, false, false],
    )
    .unwrap();
    scene.put(PANEL + 0x200, 0);
    assert!(
        Lighting::synchronize(&mut lights, &dispatch, &memory, &scene, PANEL, [false; 4]).is_none()
    );
    assert!(!dispatch.suppress(EVENTS));
    scene.put(PANEL + 0x200, CAMERA_BASE);
    Lighting::synchronize(&mut lights, &dispatch, &memory, &scene, PANEL, [false; 4]).unwrap();
    assert_eq!(*scene.calls.borrow(), [EVENTS + 3 * 256, EVENTS + 2 * 256]);
    assert!(dispatch.suppress(EVENTS));
}

#[test]
fn two_names_cannot_claim_the_same_trigger() {
    let scene = Scene::new();
    let memory = Memory(&|address, out| scene.read(address, out));
    scene.put(TABLE + 4, EVENTS);
    assert!(Lighting::bind(&memory, PANEL).is_none());
}

#[test]
fn moving_from_drums_to_bass_preserves_the_drum_fade_even_if_the_seat_is_reused() {
    let scene = Scene::new();
    let memory = Memory(&|address, out| scene.read(address, out));
    let dispatch = Dispatch::default();
    let mut lights = None;
    let mut set_ready = |ready| {
        Lighting::synchronize(&mut lights, &dispatch, &memory, &scene, PANEL, ready).unwrap();
    };
    set_ready([false, true, false, false]);
    set_ready([false; COLUMNS]);

    // The native seat script tries to stop match_curves2R before it
    // triggers match_slot02, even though the player's new role is bass.
    let drum_fade = CURVES + 2 * 256;
    let receiver = drum_fade + curves::OBJECT_OFFSET;
    scene.put(MESSAGE, MESSAGE + 16);
    scene.put(MESSAGE + 8, 0x0002_0001);
    scene.put(MESSAGE + 20, 17);
    scene.put(MESSAGE + 24, MESSAGE + 32);
    scene.put(MESSAGE + 28, 5);
    scene.bytes.borrow_mut()[0x3020..0x302f].copy_from_slice(b"stop_animation\0");
    assert!(dispatch.suppress_stop(&memory, receiver, MESSAGE));
    assert!(dispatch.suppress(EVENTS + 3 * 256));
    set_ready([true, false, false, false]);
    set_ready([true, false, false, false]);
    assert_eq!(
        *scene.stopped.borrow(),
        [drum_fade, CURVES + 3 * 256, CURVES]
    );
    assert_eq!(
        *scene.calls.borrow(),
        [EVENTS + 3 * 256, EVENTS + 2 * 256, EVENTS + 256]
    );
    assert!(!dispatch.suppress_stop(&memory, receiver + 4, MESSAGE));
    assert!(!dispatch.suppress_stop(&memory, receiver, u32::MAX));
    scene.put(MESSAGE + 20, 5);
    assert!(!dispatch.suppress_stop(&memory, receiver, MESSAGE));
    scene.put(MESSAGE + 20, 17);
    scene.put(MESSAGE + 32, 0);
    assert!(!dispatch.suppress_stop(&memory, receiver, MESSAGE));
    dispatch.clear();
    assert!(!dispatch.suppress_stop(&memory, receiver, MESSAGE));
}

#[test]
fn a_mismatched_curve_releases_both_filters_before_any_more_calls() {
    let scene = Scene::new();
    let memory = Memory(&|address, out| scene.read(address, out));
    let dispatch = Dispatch::default();
    let mut lights = None;
    Lighting::synchronize(&mut lights, &dispatch, &memory, &scene, PANEL, [false; 4]).unwrap();
    scene.put(EVENTS + 0x90, CURVES + 256);
    assert!(
        Lighting::synchronize(&mut lights, &dispatch, &memory, &scene, PANEL, [true; 4]).is_none()
    );
    assert!(!dispatch.suppress(EVENTS));
    assert!(scene.stopped.borrow().is_empty());
    assert!(scene.calls.borrow().is_empty());
}
