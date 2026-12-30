use super::super::profile_dialog::Binding;
use super::*;
use std::cell::RefCell;

const USER: u32 = 0x1000;
const MESSAGE: u32 = 0x1800;

fn notice() -> Fixture {
    let mut guest = Fixture::menu();
    guest.set(SCREEN, 0xabc8b0);
    guest.set(SCREEN + 0x18, 0x2900);
    guest.0[0x2900..0x290c].copy_from_slice(b"save_screen\0");
    guest.set(SCREEN + 0x40, 0x39);
    guest.set(DIRECTORY + 8, 3);
    guest.set(SECOND + 0x4c, 0x2700);
    for (index, (name, base)) in [
        ("username.lbl", USER),
        ("msg.lbl", MESSAGE),
        ("option1.btn", SECOND),
    ]
    .into_iter()
    .enumerate()
    {
        let key = 0x2a00 + index * 64;
        guest.0[key..key + name.len()].copy_from_slice(name.as_bytes());
        let object = if base == SECOND {
            base + 0x1f8
        } else {
            guest.set(base, 0xabae48);
            guest.set(base + 4, 0x0100_0000);
            guest.set(base + 0x238, 0xabafd0);
            base + 0x238
        };
        guest.set(object + 12, object);
        guest.set(object + 28, DIRECTORY);
        guest.set(TABLE + 8 * index as u32, key as u32);
        guest.set(TABLE + 8 * index as u32 + 4, object);
    }
    guest
}

#[test]
fn only_the_interactive_autosave_notice_can_host_setup() {
    assert!(notice().with_memory(Binding::read).is_some());
    assert!(notice().with_memory(profile_dialog::autosave_notice));
    for address in [
        SCREEN,
        SCREEN + 0x40,
        SCREEN + 0x18,
        DIRECTORY + 0x1f4,
        USER + 0x254,
        MESSAGE + 4,
        SECOND + 0x214,
    ] {
        let mut guest = notice();
        guest.set(address, 1);
        assert!(guest.with_memory(Binding::read).is_none());
        assert!(!guest.with_memory(profile_dialog::autosave_notice));
    }
}

#[test]
fn nested_draws_and_failed_writes_preserve_the_original_captions() {
    let guest = notice();
    let binding = guest.with_memory(Binding::read).unwrap();
    let bytes = RefCell::new(guest.0);
    let read = |p: u32, out: &mut [u8]| {
        out.copy_from_slice(&bytes.borrow()[p as usize..][..out.len()]);
        true
    };
    let draw = |token, fail| {
        binding.captions(&Memory(&read), token, |edit| {
            let (address, value) = edit.bytes();
            if fail && address == MESSAGE + 4 {
                return false;
            }
            bytes.borrow_mut()[address as usize] = value[0];
            true
        })
    };
    assert!(draw(0, true).is_none());
    let token = draw(0, false).unwrap();
    assert!(draw(0, false).is_none());
    assert!(draw(token + 1, false).is_none());
    assert_eq!(draw(token, false), Some(token));
    assert_eq!(bytes.into_inner(), notice().0);
}

#[test]
fn player_settings_follow_named_controls_across_layout_changes() {
    let mut guest = notice();
    guest.set(SCREEN, 0xac3998);
    for (p, name) in [
        (0x2900, "options_gameplay_screen"),
        (0x2a00, "gamertag.lbl"),
        (0x2a40, "gameplay_options.lbl"),
        (0x2a80, "hardcore_icon.btn"),
    ] {
        guest.0[p..p + name.len()].copy_from_slice(name.as_bytes());
        guest.0[p + name.len()] = 0;
    }
    guest.0[0x2c00..0x2c04].copy_from_slice(b"esl\0");
    let read = |fixture: &Fixture| {
        fixture.with_memory(|memory| {
            let copy = |address, out: &mut [u8]| {
                if address == locale::LANGUAGE {
                    out.copy_from_slice(&0x2c00u32.to_be_bytes());
                    return true;
                }
                (memory.0)(address, out)
            };
            Binding::read(&Memory(&copy))
        })
    };
    let original = read(&guest);
    assert!(original.is_some());
    guest.set(SECOND + 0x90, 150f32.to_bits());
    guest.set(SECOND + 0x98, (-15f32).to_bits());
    guest.set(SECOND + 0x18c, 22f32.to_bits());
    assert!(read(&guest) == original);
    guest.set(USER + 0x254, DIRECTORY + 4);
    assert!(read(&guest).is_none());
    guest.set(USER + 0x254, DIRECTORY);
    guest.0[0x2a80] = b'x';
    assert!(read(&guest).is_none());
}
