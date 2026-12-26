use super::super::{Component, GROUP, Icon, LABEL, PANEL_DIRECTORY};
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
        self.put(BASS, u32::from_be_bytes(*b"B\0\0\0"));
        self.put(GUITAR, u32::from_be_bytes(*b"G\0\0\0"));
        Stage {
            lighting: None,
            screen: SCREEN,
            panels,
            root: ROOT,
            hidden: [JOIN, GLOW]
                .map(|base| (self.component(base, GROUP), base + 0x14, 1))
                .into(),
            icons: vec![Icon {
                label: self.component(ICON, LABEL),
                source: self.component(SOURCE, LABEL),
                glyph: BASS,
                original: [0; 12],
                position: [0; 12],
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
        assert_eq!(entry, SET_DISPLAY_TEXT);
        assert_eq!(args, [ICON.into(), BASS.into(), 1, 0]);
        self.put(ICON + 0x15c, BASS);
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
    let scene = Scene(RefCell::new(vec![0; 0x2200]));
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
fn late_seat_refresh_cannot_leak_prompts_glow_or_the_old_instrument_into_draw() {
    let scene = Scene(RefCell::new(vec![0; 0x2200]));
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
