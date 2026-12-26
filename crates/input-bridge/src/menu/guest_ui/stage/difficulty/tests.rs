use super::*;
use std::cell::RefCell;

const PANEL: u32 = 0x1000;
const PARENT: u32 = 0x3000;
const CAMERA: u32 = 0x5000;
const ROOT: u32 = 0x6000;
const CONTENT: u32 = 0x6300;

#[derive(Default)]
struct Calls(RefCell<Vec<u32>>);
impl Guest for Calls {
    fn call(&self, entry: u32, args: [u64; 4]) -> Option<u32> {
        assert_eq!(entry, INVALIDATE_TRANSFORM);
        self.0.borrow_mut().push(args[0] as u32);
        Some(0)
    }
    fn word(&self, _: u32) -> Option<u32> {
        None
    }
    fn initialize(&self, _: u32, _: &[u8]) -> bool {
        false
    }
}

fn fixture() -> Vec<u8> {
    let mut memory = vec![0; 0x7000];
    let mut put = |address: u32, value: u32| {
        memory[address as usize..][..4].copy_from_slice(&value.to_be_bytes());
    };
    put(CAMERA, 0xb041e8);
    put(CAMERA + 0x180, 1f32.to_bits());
    put(CAMERA + 0x1b8, 1f32.to_bits());
    put(CONTENT, GROUP);
    put(CONTENT + 0x170, 0xafc9e0);
    put(CONTENT + 0x17c, CONTENT + 0x170);
    put(CONTENT + 0x18c, ROOT);
    put(CONTENT + GROUP_TRANSFORM, 0xafc958);
    put(CONTENT + GROUP_TRANSFORM + 12, ROOT + TRANSFORM);
    for index in 0..4 {
        let directory = PANEL + index * 0x400;
        let parent = PARENT + index * 0x400;
        for (base, kind, offset, vtable) in [
            (directory, PANEL_DIRECTORY, 0x250, 0xaf0334),
            (parent, GROUP, 0x170, 0xafc9e0),
        ] {
            put(base, kind);
            put(base + offset, vtable);
            put(base + offset + 12, base + offset);
            put(base + offset + 28, ROOT);
        }
        put(directory + TRANSFORM, 0xaf025c);
        put(directory + TRANSFORM + 12, parent + GROUP_TRANSFORM);
        put(directory + 0x200, CAMERA);
        put(parent + GROUP_TRANSFORM, 0xafc958);
        put(directory + 0xf0, 1f32.to_bits());
        put(directory + 0xf8, 0.125f32.to_bits());
        put(directory + 0x130, 1f32.to_bits());
    }
    memory
}

fn scene() -> Scene {
    let panels = std::array::from_fn(|seat| {
        let offset = seat as u32 * 0x400;
        Panel {
            directory: Component {
                base: PANEL + offset,
                owner: ROOT,
                kind: PANEL_DIRECTORY,
            },
            parent: Component {
                base: PARENT + offset,
                owner: ROOT,
                kind: GROUP,
            },
            original: [0.; 3],
            current: [0.; 3],
        }
    });
    Scene {
        handedness: [const { None }; 4],
        contrast: None,
        screen: 1,
        content: Content {
            group: Component {
                base: CONTENT,
                owner: ROOT,
                kind: GROUP,
            },
            original_height: 0.,
        },
        panels,
        anchors: None,
    }
}

fn copy(memory: &[u8], address: u32, out: &mut [u8]) -> bool {
    let start = address as usize;
    let Some(bytes) = memory.get(start..start + out.len()) else {
        return false;
    };
    out.copy_from_slice(bytes);
    true
}

#[test]
fn moves_only_occupied_panels_once_and_restores_both_when_leaving() {
    let bytes = fixture();
    let memory = Memory(&|address, out| copy(&bytes, address, out));
    let mut scene = scene();
    let guest = Calls::default();
    let edits = RefCell::new(Vec::new());
    let heights = RefCell::new(Vec::new());
    let write = |edit: Property| {
        let (address, bytes) = edit.bytes();
        if address == CONTENT + GROUP_HEIGHT {
            heights
                .borrow_mut()
                .push(f32::from_be_bytes(bytes.try_into().unwrap()));
            return true;
        }
        edits
            .borrow_mut()
            .push((address, vector(bytes, 0).unwrap()));
        true
    };
    let anchors = Some([Some(0.42), None, None, Some(0.25)]);
    for _ in 0..2 {
        scene.align(&memory, &guest, &write, anchors).unwrap();
    }
    assert_eq!(
        *guest.0.borrow(),
        [
            PANEL + TRANSFORM,
            PANEL + 0xc00 + TRANSFORM,
            CONTENT + GROUP_TRANSFORM
        ]
    );
    assert_eq!(edits.borrow()[0].0, PANEL + TRANSLATION);
    assert_eq!(edits.borrow()[1].0, PANEL + 0xc00 + TRANSLATION);
    assert!(edits.borrow()[0].1[0] > edits.borrow()[1].1[0]);
    for (_, [x, y, z]) in edits.borrow().iter().copied() {
        assert_eq!(y, 0.);
        assert_eq!(z, x * 0.125);
    }
    scene.align(&memory, &guest, &write, None).unwrap();
    assert_eq!(*heights.borrow(), [CONTENT_LIFT_UNITS, 0.]);
    assert_eq!(
        edits.borrow()[2..],
        [
            (PANEL + TRANSLATION, [0.; 3]),
            (PANEL + 0xc00 + TRANSLATION, [0.; 3])
        ]
    );
}

#[test]
fn camera_motion_realigns_panels_after_the_renderer_updates_world_transforms() {
    let mut bytes = fixture();
    let scene = scene();
    let panel = &scene.panels[0];
    let position = |bytes: &[u8]| {
        panel.position(
            &Memory(&|address, out| copy(bytes, address, out)),
            Some(0.25),
        )
    };
    let initial = position(&bytes).unwrap();
    bytes[(PANEL + 0x170) as usize] = 1;
    assert_eq!(position(&bytes), Some(panel.current));
    bytes[(PANEL + 0x170) as usize] = 0;
    bytes[(CAMERA + 0x1b8) as usize..][..4].copy_from_slice(&2f32.to_be_bytes());
    let moved = position(&bytes).unwrap();
    assert_eq!(moved[0], initial[0] * 2.);
}

#[test]
fn failed_second_write_restores_the_first_panel() {
    let bytes = fixture();
    let memory = Memory(&|address, out| copy(&bytes, address, out));
    let mut scene = scene();
    let guest = Calls::default();
    let anchors = Some([Some(0.25), None, None, Some(0.76)]);
    let write = |edit: Property| edit.bytes().0 == PANEL + TRANSLATION;
    assert!(scene.align(&memory, &guest, &write, anchors).is_none());
    assert_eq!(scene.panels[0].current, scene.panels[0].original);
    assert_eq!(*guest.0.borrow(), [PANEL + TRANSFORM; 2]);
}

#[test]
fn stale_last_panel_prevents_writes_to_the_entire_lineup() {
    let mut bytes = fixture();
    bytes[(PANEL + 0xc00 + TRANSFORM + 12) as usize..][..4].fill(0);
    let memory = Memory(&|address, out| copy(&bytes, address, out));
    let mut scene = scene();
    let guest = Calls::default();
    let result = scene.align(
        &memory,
        &guest,
        &|_| panic!("unvalidated seat"),
        Some([Some(0.25), None, None, Some(0.42)]),
    );
    assert!(result.is_none());
    assert!(guest.0.borrow().is_empty());
}

#[test]
fn handedness_replaces_only_the_named_label_and_restores_the_native_opacity() {
    const LABEL: u32 = 0x3600;
    const TEXT: u32 = 0x3900;
    const LINE: u32 = 0x3b00;
    const NAME: u32 = 0x3c00;
    const TABLE: u32 = 0x3d00;
    const OPACITY: u32 = LABEL + 0x1d0;
    let mut bytes = fixture();
    let mut put = |address: u32, value: u32| {
        bytes[address as usize..][..4].copy_from_slice(&value.to_be_bytes());
    };
    put(PANEL + 4, TABLE);
    put(PANEL + 8, 1);
    put(TABLE, NAME);
    put(TABLE + 4, LABEL + 0x238);
    put(LABEL, super::super::LABEL);
    put(LABEL + 0x238, 0xabafd0);
    put(LABEL + 0x244, LABEL + 0x238);
    put(LABEL + 0x254, PANEL);
    put(LABEL + 0xa0, 0.1f32.to_bits());
    put(LABEL + 0xc8, 0.1f32.to_bits());
    put(CAMERA + 0x1a4, 1f32.to_bits());
    put(LABEL + 0x148, TEXT);
    put(TEXT, 0xb00608);
    put(TEXT + 0xfc, LINE);
    put(TEXT + 0x100, LINE + 80);
    put(LINE, 1f32.to_bits());
    put(LINE + 0x48, 1f32.to_bits());
    put(OPACITY, 0.75f32.to_bits());
    bytes[LABEL as usize + 4] = 1;
    let name = b"style_icon.lbl";
    bytes[NAME as usize..][..name.len()].copy_from_slice(name);
    let bytes = RefCell::new(bytes);
    let read = |address, out: &mut [u8]| copy(&bytes.borrow(), address, out);
    let memory = Memory(&read);
    let write = |edit: Property| {
        let (address, value) = edit.bytes();
        assert_eq!(address, OPACITY);
        bytes.borrow_mut()[address as usize..][..4].copy_from_slice(value);
        true
    };
    let mut label = handedness::Label::bind(&memory, PANEL).unwrap();
    assert!(
        label
            .update(&memory, Some(Device::Xbox), &|_| false)
            .is_none()
    );
    assert!(label.update(&memory, Some(Device::Xbox), &write).is_some());
    assert_eq!(memory.read(OPACITY), Some([0; 4]));
    assert!(label.update(&memory, None, &write).is_none());
    assert_eq!(memory.read(OPACITY), Some(0.75f32.to_be_bytes()));
    bytes.borrow_mut()[NAME as usize] = b'x';
    assert!(handedness::Label::bind(&memory, PANEL).is_none());
}
