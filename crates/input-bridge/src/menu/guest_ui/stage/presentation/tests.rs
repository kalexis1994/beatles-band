use super::super::{
    Component, Directory, GROUP, Icon, LABEL, PANEL_DIRECTORY, TRANS_ANIM,
    role_effects::RoleEffects, suppress_stage_animation,
};
use super::*;
use std::cell::RefCell;
use std::time::{Duration, Instant};

const SCREEN: u32 = 0x100;
const ROOT: u32 = 0x600;
const SLOT: u32 = 0x700;
const GLOW: u32 = 0x1000;
const JOIN: u32 = 0x1200;
const ICON: u32 = 0x1400;
const SOURCE: u32 = 0x1800;
const BASS: u32 = 0x2000;
const GUITAR: u32 = 0x2010;
const PULSE: u32 = 0x2200;
const SINGLE_ICON: u32 = 0x2400;
const ANIMATION: u32 = 0x2600;
const MESSAGE: u32 = 0x2700;

struct Scene(RefCell<Vec<u8>>);

impl Scene {
    fn put(&self, at: u32, value: u32) {
        self.0.borrow_mut()[at as usize..][..4].copy_from_slice(&value.to_be_bytes());
    }

    fn component(&self, base: u32, kind: u32) -> Component {
        let (offset, vtable) = Component::layout(kind).unwrap();
        let object = base + offset;
        self.put(base, kind);
        self.put(object, vtable);
        self.put(object + 12, object);
        self.put(object + 28, SLOT);
        Component {
            base,
            owner: SLOT,
            kind,
        }
    }

    fn bind(&self) -> Stage {
        self.put(SCREEN, lobby::MATCHMAKING_SCREEN);
        self.put(SCREEN + 0x30, 0x500);
        self.put(0x504, ROOT);
        self.put(ROOT, PANEL_DIRECTORY);
        self.put(SCREEN + 0x4c, 0x200);
        self.put(SCREEN + 0x50, 0x210);
        let panels = std::array::from_fn(|index| {
            let index = index as u32;
            let slot = 0x300 + index * 0x40;
            self.put(0x200 + index * 4, slot);
            self.put(slot, 0x00ab_8998);
            self.put(slot + 0x2c, SCREEN);
            self.put(slot + 0x30, index);
            self.put(slot + 0x34, SLOT + index * 0x100);
            SLOT + index * 0x100
        });
        self.put(SOURCE + 0x15c, BASS);
        self.put(ICON + LABEL_TEXT_SIZE as u32, 160f32.to_bits());
        self.put(BASS, u32::from_be_bytes(*b"B\0\0\0"));
        self.put(GUITAR, u32::from_be_bytes(*b"G\0\0\0"));
        let label = self.component(ICON, LABEL);
        let slot = pulse_slot(self);
        let memory = Memory(&|address, out| self.read(address, out));
        Stage {
            meters: None,
            meter_anchors: [None; 3],
            lighting: None,
            screen: SCREEN,
            panels,
            root: ROOT,
            hidden: [JOIN]
                .map(|base| (self.component(base, GROUP), base + 0x14, 1))
                .into(),
            icons: vec![Icon {
                label,
                effects: RoleEffects::bind(&memory, &slot, label).unwrap(),
                source: self.component(SOURCE, LABEL),
                glyph: BASS,
                original: [0; 12],
                position: [0; 12],
                text_size: 160f32.to_be_bytes(),
                opacity: 1f32.to_be_bytes(),
            }],
            opened: Instant::now() - Duration::from_secs(1),
        }
    }

    fn read(&self, address: u32, out: &mut [u8]) -> bool {
        out.copy_from_slice(&self.0.borrow()[address as usize..][..out.len()]);
        true
    }

    fn draw(&self, directory: u32) {
        let memory = Memory(&|address, out| self.read(address, out));
        prepare_draw(directory, &memory, self, |edit| {
            let (address, bytes) = edit.bytes();
            self.0.borrow_mut()[address as usize..][..bytes.len()].copy_from_slice(bytes);
            true
        });
    }
}

impl Guest for Scene {
    fn call(&self, entry: u32, args: [u64; 4]) -> Option<u32> {
        if entry == INVALIDATE_TRANSFORM {
            assert_eq!(args, [(PULSE + 0x50).into(), 0, 0, 0]);
            self.put(PULSE + 0xf0, 1);
            return Some(0);
        }
        assert_eq!(entry, SET_DISPLAY_TEXT);
        assert_eq!(args, [ICON.into(), BASS.into(), 1, 0]);
        self.put(ICON + 0x15c, BASS);
        self.put(ICON + 0x148, 0x1c00);
        self.put(0x1c00 + 0x140, self.word(ICON + LABEL_TEXT_SIZE as u32)?);
        Some(0)
    }
    fn word(&self, address: u32) -> Option<u32> {
        word(&self.0.borrow(), address as usize)
    }
    fn initialize(&self, _: u32, _: &[u8]) -> bool {
        false
    }
}

#[test]
fn only_the_active_stage_can_override_an_instrument_label() {
    let scene = Scene(RefCell::new(vec![0; 0x2800]));
    let memory = Memory(&|address, out| scene.read(address, out));
    ACTIVE.with(|state| state.scene.replace(Some(scene.bind())));
    assert!(owns_instrument_label(&memory, ICON));
    assert!(!owns_instrument_label(&memory, SOURCE));
    scene.put(ICON + 0x238 + 28, SLOT + 0x100);
    assert!(!owns_instrument_label(&memory, ICON));
    scene.put(ICON + 0x238 + 28, SLOT);
    scene.put(0x334, SLOT + 4);
    assert!(!owns_instrument_label(&memory, ICON));
    scene.put(0x334, SLOT);
    ACTIVE.with(|state| state.scene.take());
    assert!(!owns_instrument_label(&memory, ICON));
}

#[test]
fn availability_effects_are_filtered_before_the_first_size_snapshot() {
    use super::super::{lighting::UI_TRIGGER, owns_trigger};
    let scene = Scene(RefCell::new(vec![0; 0x2800]));
    let memory = Memory(&|address, out| scene.read(address, out));
    let trigger = 0x1100;
    scene.component(ICON, LABEL);
    for (address, value) in [
        (SLOT, PANEL_DIRECTORY),
        (SLOT + 4, 0xb00),
        (SLOT + 8, 2),
        (0xb00, 0xc00),
        (0xb04, ICON + 0x238),
        (0xb08, 0xc40),
        (0xb0c, trigger),
        (trigger, UI_TRIGGER),
        (trigger + 12, trigger),
        (trigger + 24, 0xc40),
        (trigger + 28, SLOT),
    ] {
        scene.put(address, value);
    }
    let name = |at: usize, text: &str| {
        scene.0.borrow_mut()[at..at + text.len()].copy_from_slice(text.as_bytes());
    };
    name(0xc00, "slot_instrument_icon.lbl\0");
    name(0xc40, "instrument_icon_enabled.trg\0");
    assert!(!owns_trigger(&memory, trigger));
    ACTIVE.with(|state| state.local_quickplay.set(true));
    assert!(owns_trigger(&memory, trigger));
    name(0xc40, "instrument_icon_disabled.trg\0");
    assert!(owns_trigger(&memory, trigger));
    scene.put(0xb0c, trigger + 4);
    assert!(!owns_trigger(&memory, trigger));
    scene.put(0xb0c, trigger);
    name(0xc40, "ready.trg\0");
    assert!(!owns_trigger(&memory, trigger));
    ACTIVE.with(|state| state.local_quickplay.set(false));
}

fn pulse_slot(scene: &Scene) -> Directory {
    scene.component(GLOW, GROUP);
    scene.component(PULSE, GROUP);
    scene.component(SINGLE_ICON, GROUP);
    scene.component(ANIMATION, TRANS_ANIM);
    let slot = Directory {
        address: SLOT,
        entries: vec![
            ("ready_glow.grp".into(), GLOW + 0x170),
            ("button_pulse_DO_NOT_HIDE.grp".into(), PULSE + 0x170),
            ("slot_single_inst_icon.grp".into(), SINGLE_ICON + 0x170),
            ("button_pulse.tnm".into(), ANIMATION + 0x54),
        ],
    };
    scene.put(GLOW + 0x5c, SINGLE_ICON + 0x50);
    scene.put(ICON + 0x4c, SINGLE_ICON + 0x50);
    scene.put(SINGLE_ICON + 0x5c, PULSE + 0x50);
    scene.put(PULSE + 0x50, 0xafc958);
    scene.put(PULSE + 0x84, 1f32.to_bits());
    scene.put(PULSE + 0xa8, 90f32.to_bits());
    scene.put(ANIMATION + 0x14, PULSE + 0x50);
    scene.put(ANIMATION + 0x18, PULSE + 0x170);
    slot
}

#[test]
fn only_the_bound_seat_animation_request_is_consumed() {
    let scene = Scene(RefCell::new(vec![0; 0x2800]));
    let memory = Memory(&|address, out| scene.read(address, out));
    ACTIVE.with(|state| state.scene.replace(Some(scene.bind())));
    let object = ANIMATION + 0x54;
    let request = || suppress_stage_animation(&memory, object, MESSAGE);
    scene.put(MESSAGE, 0x2720);
    scene.put(MESSAGE + 8, 0x20001);
    scene.put(0x2720, 0x2740);
    scene.put(0x2724, 5);
    scene.put(0x2728, 0x2760);
    scene.put(0x272c, 5);
    scene.0.borrow_mut()[0x2740..][..17].copy_from_slice(b"button_pulse.tnm\0");
    scene.0.borrow_mut()[0x2760..][..8].copy_from_slice(b"animate\0");
    assert!(request());
    assert!(!suppress_stage_animation(&memory, object + 4, MESSAGE));
    scene.put(MESSAGE + 8, 0x30001);
    assert!(!request());
    scene.put(MESSAGE + 8, 0x20001);
    scene.put(0x272c, 17);
    assert!(!request());
    scene.put(0x272c, 5);
    scene.put(ANIMATION + 0x14, JOIN + 0x50);
    assert!(!request());
    scene.put(ANIMATION + 0x14, PULSE + 0x50);
    ACTIVE.with(|state| state.scene.take());
    assert!(!request());
}

#[test]
fn restoring_a_ready_role_shows_the_glow_without_replaying_the_pulse() {
    let scene = Scene(RefCell::new(vec![0; 0x2800]));
    let mut stage = scene.bind();
    stage.icons[0].effects.ready = true;
    ACTIVE.with(|state| state.scene.replace(Some(stage)));
    scene.draw(ROOT);
    assert_eq!(scene.word(GLOW + 0x14), Some(1 << 24));
    ACTIVE.with(|state| {
        let mut stage = state.scene.borrow_mut();
        stage.as_mut().unwrap().icons[0].effects.ready = false;
    });
    scene.draw(ROOT);
    assert_eq!(scene.word(GLOW + 0x14), Some(0));
    ACTIVE.with(|state| state.scene.take());
}

#[test]
fn native_seat_pulses_cannot_resize_an_unchanged_role_glyph() {
    let scene = Scene(RefCell::new(vec![0; 0x2800]));
    ACTIVE.with(|state| state.scene.replace(Some(scene.bind())));
    scene.put(ICON + 0x15c, BASS);
    for size in [178f32, 169., 162.] {
        scene.put(ICON + LABEL_TEXT_SIZE as u32, size.to_bits());
        scene.put(0x1c00 + 0x140, size.to_bits());
        scene.draw(SLOT);
        assert_eq!(
            scene.word(ICON + LABEL_TEXT_SIZE as u32),
            Some(size.to_bits())
        );
        scene.draw(ROOT);
        assert_eq!(
            scene.word(ICON + LABEL_TEXT_SIZE as u32),
            Some(160f32.to_bits())
        );
        assert_eq!(scene.word(0x1c00 + 0x140), Some(160f32.to_bits()));
    }
    ACTIVE.with(|state| state.scene.take());
    scene.put(ICON + LABEL_TEXT_SIZE as u32, 173f32.to_bits());
    scene.draw(ROOT);
    assert_eq!(
        scene.word(ICON + LABEL_TEXT_SIZE as u32),
        Some(173f32.to_bits())
    );
}

#[test]
fn late_seat_refresh_cannot_leak_prompts_glow_or_the_old_instrument_into_draw() {
    let scene = Scene(RefCell::new(vec![0; 0x2800]));
    ACTIVE.with(|state| state.scene.replace(Some(scene.bind())));
    for _ in 0..2 {
        // Admission scripts run after polling, including on cancellation.
        scene.put(JOIN + 0x14, 1 << 24);
        scene.put(GLOW + 0x14, 1 << 24);
        scene.put(ICON + 0x15c, GUITAR);
        scene.draw(SLOT);
        assert_eq!(scene.word(JOIN + 0x14), Some(1 << 24));
        assert_eq!(scene.word(ICON + 0x15c), Some(GUITAR));
        scene.draw(ROOT);
        assert_eq!(scene.word(JOIN + 0x14), Some(0));
        assert_eq!(scene.word(GLOW + 0x14), Some(0));
        assert_eq!(scene.word(ICON + 0x15c), Some(BASS));
    }
    scene.put(0x334, SLOT + 4);
    scene.put(GLOW + 0x14, 1 << 24);
    scene.draw(ROOT);
    assert_eq!(scene.word(GLOW + 0x14), Some(1 << 24));
    ACTIVE.with(|state| state.scene.take());
}
