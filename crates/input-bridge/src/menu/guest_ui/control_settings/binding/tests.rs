use super::*;
use crate::menu::layout::{Bounds, Target};

fn write(bytes: &mut [u8], address: usize, value: u32) {
    bytes[address..address + 4].copy_from_slice(&value.to_be_bytes());
}

fn fixture() -> (Vec<u8>, Layout) {
    fixture_for(0xac3440, "main_screen_2_popup", &OPTIONS)
}

fn fixture_for(screen_type: u32, screen_name: &str, buttons: &[(&str, &str)]) -> (Vec<u8>, Layout) {
    let mut bytes = vec![0u8; 0x4000];
    let mut layout = Layout {
        screen: 0x100,
        directory: 0x800,
        ..Default::default()
    };
    write(&mut bytes, 0x100, screen_type);
    write(&mut bytes, 0x118, 0x200);
    bytes[0x200..][..screen_name.len()].copy_from_slice(screen_name.as_bytes());
    for (i, (name, token)) in buttons.iter().enumerate() {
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

#[test]
fn game_settings_uses_only_its_four_owned_buttons() {
    let (mut bytes, mut layout) = fixture_for(0xac3998, "global_options_screen", &GAME_OPTIONS);
    let (binding, _) = read(&bytes, &layout).unwrap();
    assert!(binding.game_options);
    assert_eq!(binding.last(), 0x1c00);
    assert_eq!(binding.active_buttons().len(), 4);
    assert!(!binding.contains(0));
    layout.rows.reverse();
    write(&mut bytes, 0x1c98, 50f32.to_bits());
    assert!(read(&bytes, &layout).unwrap().0 == binding);
    write(&mut bytes, 0x1f00, 0);
    assert!(read(&bytes, &layout).is_none());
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

#[test]
fn extended_list_keeps_its_center_and_restores_only_owned_transforms() {
    use crate::menu::{dispatch::Guest, guest_ui::stage::Property};
    use std::cell::RefCell;

    struct Buttons(RefCell<Vec<u8>>);
    impl Guest for Buttons {
        fn word(&self, address: u32) -> Option<u32> {
            word(&self.0.borrow(), address as usize)
        }
        fn call(&self, entry: u32, _: [u64; 4]) -> Option<u32> {
            assert_eq!(entry, 0x0049_a228);
            Some(0)
        }
        fn initialize(&self, _: u32, _: &[u8]) -> bool {
            false
        }
    }

    let (bytes, mut layout) = fixture();
    layout.rows.reverse();
    let (binding, _) = read(&bytes, &layout).unwrap();
    let guest = Buttons(RefCell::new(bytes));
    let change = |edit: Property| {
        let (address, bytes) = edit.bytes();
        guest.0.borrow_mut()[address as usize..][..bytes.len()].copy_from_slice(bytes);
        true
    };
    let height = |i: usize| f32::from_bits(guest.word(binding.buttons[i] + 0x98).unwrap());
    let mut placement = Placement::default();
    let (options, layout) = fixture_for(0xac3998, "global_options_screen", &GAME_OPTIONS);
    let (game, _) = read(&options, &layout).unwrap();
    let native = Buttons(RefCell::new(options));
    assert_eq!(
        placement.center(
            game,
            &native,
            &|_| panic!("Game Settings must keep its native selectors aligned"),
            2
        ),
        Some(false)
    );
    for extra in [4, 3, 0, 4] {
        assert_eq!(
            placement.center(binding, &guest, &change, extra),
            Some(true)
        );
        let last = height(4) - extra as f32 * 10.;
        assert_eq!((height(0) + last) / 2., 70.);
        assert_eq!(
            placement.center(binding, &guest, &change, extra),
            Some(false)
        );
    }
    for (index, base) in binding.buttons.iter().enumerate() {
        write(
            &mut guest.0.borrow_mut(),
            *base as usize + 0x98,
            (100. - index as f32 * 6.).to_bits(),
        );
    }
    assert_eq!(placement.center(binding, &guest, &change, 4), Some(true));
    assert_eq!((height(0), height(4)), (112., 88.));
    write(
        &mut guest.0.borrow_mut(),
        binding.buttons[1] as usize + 0x214,
        0,
    );
    placement.restore(binding, &guest, &change);
    assert_eq!((height(0), height(1), height(4)), (100., 106., 76.));
}
