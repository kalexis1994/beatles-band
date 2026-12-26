use super::*;
use crate::menu::layout::{Bounds, Target};

fn write(bytes: &mut [u8], address: usize, value: u32) {
    bytes[address..address + 4].copy_from_slice(&value.to_be_bytes());
}

fn fixture() -> (Vec<u8>, Layout) {
    let mut bytes = vec![0u8; 0x4000];
    let mut layout = Layout {
        screen: 0x100,
        directory: 0x800,
        ..Default::default()
    };
    write(&mut bytes, 0x100, 0xac3440);
    write(&mut bytes, 0x118, 0x200);
    bytes[0x200..][..19].copy_from_slice(b"main_screen_2_popup");
    for (i, (name, token)) in OPTIONS.iter().enumerate() {
        let base = 0x1000 + i * 0x400;
        for (offset, value) in [
            (0, 0xac7300),
            (4, 0x01000000),
            (0x40, 0xac73a4),
            (0x4c, 0x900),
            (0x98, (90. - i as f32 * 10.).to_bits()),
            (0x160, base as u32 + 0x300),
            (0x1f8, 0xac745c),
            (0x204, base as u32 + 0x1f8),
            (0x210, base as u32 + 0x340),
            (0x214, 0x800),
        ] {
            write(&mut bytes, base + offset, value);
        }
        bytes[base + 0x340..][..name.len()].copy_from_slice(name.as_bytes());
        bytes[base + 0x300..][..token.len()].copy_from_slice(token.as_bytes());
        layout.rows.push(Target {
            id: base as u32,
            action: None,
            bounds: Bounds::between([0.; 2], [1.; 2]),
            anchor: [0.; 3],
            scale: [1.; 2],
        });
    }
    (bytes, layout)
}

fn read(bytes: &[u8], layout: &Layout) -> Option<(Binding, f32)> {
    let copy = |address: u32, out: &mut [u8]| {
        let Some(slice) = bytes
            .get(address as usize..)
            .and_then(|b| b.get(..out.len()))
        else {
            return false;
        };
        out.copy_from_slice(slice);
        true
    };
    let memory = Memory(&copy);
    let binding = Binding::read(&memory, layout)?;
    Some((binding, binding.height(&memory, 5)?))
}

#[test]
fn button_tokens_identify_options_even_when_layout_or_directory_order_changes() {
    let (mut bytes, mut layout) = fixture();
    let (first, z) = read(&bytes, &layout).unwrap();
    assert_eq!(z, 40.);
    layout.rows.reverse();
    layout.rows[0].scale = [2., 3.];
    write(&mut bytes, 0x2098, 42f32.to_bits());
    let (moved, z) = read(&bytes, &layout).unwrap();
    assert!(first == moved);
    assert_eq!(z, 24.);
}

#[test]
fn shared_popup_foreign_owner_or_extra_visible_slots_preserve_native_ui() {
    for address in [0x100, 0x200, 0x1300, 0x1340, 0x144c, 0x1604, 0x1614, 0x2004] {
        let (mut bytes, layout) = fixture();
        write(&mut bytes, address, 0);
        assert!(read(&bytes, &layout).is_none());
    }
    let (bytes, mut layout) = fixture();
    layout.rows.push(layout.rows[0]);
    assert!(read(&bytes, &layout).is_none());
}
