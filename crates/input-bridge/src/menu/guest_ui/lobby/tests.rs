use super::super::{BAND_UI, BAND_UI_VTABLE};
use super::*;
use crate::menu::dispatch::Guest;
use std::cell::Cell;

const SCREEN: u32 = 0x100;
const SLOTS: u32 = 0x200;
const MANAGER: u32 = 0x800;
const USERS: u32 = 0x900;
const PLAYER: u32 = 0x1000;

#[derive(Clone)]
struct Fixture(Vec<u8>);

impl Fixture {
    fn write(&mut self, at: u32, value: u32) {
        self.0[at as usize..][..4].copy_from_slice(&value.to_be_bytes());
    }

    fn lobby() -> Self {
        let mut guest = Self(vec![0; 0x2400]);
        guest.write(SCREEN, MATCHMAKING_SCREEN);
        guest.write(SCREEN + 0x4c, SLOTS);
        guest.write(SCREEN + 0x50, SLOTS + 16);
        for index in 0..4 {
            let slot = 0x300 + index * 0x40;
            guest.write(SLOTS + (3 - index) * 4, slot);
            guest.write(slot, MATCHMAKING_SLOT);
            guest.write(slot + 0x2c, SCREEN);
            guest.write(slot + 0x30, index);
            guest.write(slot + 0x34, 0x700);
        }
        guest.write(MANAGER, 0xab3930);
        guest.write(MANAGER + 0x34, USERS);
        guest.write(MANAGER + 0x38, USERS + 28);
        for index in 0..7 {
            let user = PLAYER + index * 0x200;
            guest.write(USERS + index * 4, user);
            guest.write(user, 0xab32f4);
            guest.write(user + 0x134, 0xab3400);
            guest.write(user + 0x140, user + 0x134);
            guest.write(user + 0x16c, index + 1);
        }
        guest
    }

    fn read(&self) -> Option<Seats> {
        let copy = |address: u32, out: &mut [u8]| {
            if address == super::super::SESSION_MANAGER {
                out.copy_from_slice(&0xb00u32.to_be_bytes());
                return true;
            }
            if address == USER_MANAGER {
                out.copy_from_slice(&MANAGER.to_be_bytes());
                return true;
            }
            let offset = if address == PAD_TABLE {
                0x2000
            } else {
                address as usize
            };
            let Some(bytes) = self.0.get(offset..).and_then(|tail| tail.get(..out.len())) else {
                return false;
            };
            out.copy_from_slice(bytes);
            true
        };
        read_seats(&Memory(&copy), SCREEN)
    }
}

#[test]
fn refreshes_seats_once_per_decoded_profile_change_on_the_active_lobby() {
    struct Calls(Cell<usize>);
    impl Guest for Calls {
        fn call(&self, entry: u32, args: [u64; 4]) -> Option<u32> {
            assert_eq!(entry, 0x000e_76d0);
            assert_eq!(args, [SCREEN.into(), 0, 0, 0]);
            self.0.set(self.0.get() + 1);
            Some(0)
        }
        fn word(&self, _: u32) -> Option<u32> {
            None
        }
        fn initialize(&self, _: u32, _: &[u8]) -> bool {
            false
        }
    }
    let calls = Calls(Cell::new(0));
    let mut fixture = Fixture::lobby();
    fixture.write(0x500, BAND_UI_VTABLE);
    fixture.write(0x520, SCREEN);
    fixture.write(SCREEN + 0x18, 0x600);
    let name = b"matchmaking_screen\0";
    fixture.0[0x600..0x600 + name.len()].copy_from_slice(name);
    let refresh = |fixture: &Fixture, previous| {
        let read = |address: u32, out: &mut [u8]| {
            let index = match address {
                BAND_UI => 0x500,
                PAD_TABLE => 0x2000,
                other => other as usize,
            };
            out.copy_from_slice(&fixture.0[index..][..out.len()]);
            true
        };
        refresh_seat_offers(&Memory(&read), &calls, previous)
    };
    let second_pad = 0x2000 + 0x68 + 0x5c;
    fixture.write(second_pad, 12);
    let strings = refresh(&fixture, None);
    assert_eq!(strings, Some([None, Some(Family::Strings), None, None]));
    assert_eq!(refresh(&fixture, strings), strings);
    fixture.write(second_pad, 14);
    fixture.write(0x504, 1);
    assert_eq!(refresh(&fixture, strings), None);
    fixture.write(0x504, 0);
    fixture.write(0x32c, SCREEN + 4);
    assert_eq!(refresh(&fixture, strings), None);
    fixture.write(0x32c, SCREEN);
    assert_eq!(calls.0.get(), 0);
    let drums = refresh(&fixture, strings);
    assert_eq!(drums, Some([None, Some(Family::Drums), None, None]));
    assert_eq!(refresh(&fixture, drums), drums);
    assert_eq!(calls.0.get(), 1);
    fixture.write(second_pad, 12);
    assert_eq!(refresh(&fixture, drums), strings);
    assert_eq!(calls.0.get(), 2);
}

#[test]
fn difficulty_requires_four_distinct_panels_on_the_local_screen() {
    let mut fixture = Fixture(vec![0; 0x1000]);
    fixture.write(SCREEN, QUICKPLAY_DIFFICULTY);
    fixture.write(SCREEN + 0x18, 0x800);
    let name = b"qp_seldiff_screen\0";
    fixture.0[0x800..0x800 + name.len()].copy_from_slice(name);
    fixture.write(SCREEN + 0x40, 0x600);
    fixture.write(SCREEN + 0x44, 0x610);
    for index in 0..4 {
        fixture.write(0x600 + index * 4, 0x900 + index * 4);
    }
    let read = |fixture: &Fixture| {
        difficulty_panels(
            &Memory(&|address, out| {
                let start = address as usize;
                let Some(bytes) = fixture.0.get(start..start + out.len()) else {
                    return false;
                };
                out.copy_from_slice(bytes);
                true
            }),
            SCREEN,
        )
    };
    assert_eq!(read(&fixture), Some([0x900, 0x904, 0x908, 0x90c]));
    for (address, value) in [
        (SCREEN, MATCHMAKING_SCREEN),
        (0x800, 0),
        (SCREEN + 0x44, 0x60c),
        (0x60c, 0x908),
        (0x604, 0),
    ] {
        let mut invalid = fixture.clone();
        invalid.write(address, value);
        assert_eq!(read(&invalid), None);
    }
}

#[test]
fn part_menu_requires_visible_buttons_owned_by_the_focused_panel() {
    let mut guest = Fixture(vec![0; 0x2400]);
    let directory = 0x300;
    let guitar = 0x1000;
    let bass = 0x1400;
    guest.write(directory, super::super::PANEL_DIRECTORY);
    guest.write(directory + 4, 0x600);
    guest.write(directory + 8, 2);
    guest.write(directory + 0x1f4, guitar);
    guest.0[0x700..0x70b].copy_from_slice(b"guitar.btn\0");
    guest.0[0x720..0x729].copy_from_slice(b"bass.btn\0");
    for (entry, name, component) in [(0x600, 0x700, guitar), (0x608, 0x720, bass)] {
        guest.write(entry, name);
        guest.write(entry + 4, component + 0x1f8);
        guest.write(component, 0xac7300);
        guest.write(component + 4, 0x0100_0000);
        guest.write(component + 0x214, directory);
        guest.write(component + 0x100, u32::from(component == guitar));
    }
    let read = |guest: &Fixture| {
        let copy = |address: u32, out: &mut [u8]| {
            let Some(bytes) = guest
                .0
                .get(address as usize..)
                .and_then(|tail| tail.get(..out.len()))
            else {
                return false;
            };
            out.copy_from_slice(bytes);
            true
        };
        part_menu(&Memory(&copy), directory)
    };
    let menu = read(&guest).unwrap();
    assert_eq!((menu.focus, menu.bass, menu.guitar), (guitar, bass, guitar));
    for (address, value) in [
        (bass + 4, 0),
        (bass + 0x214, 0x800),
        (bass + 0x100, 1),
        (directory + 0x1f4, bass),
        (0x60c, 4),
    ] {
        let mut invalid = guest.clone();
        invalid.write(address, value);
        assert!(read(&invalid).is_none(), "field {address:x}");
    }
}

#[test]
fn session_ids_map_users_to_seats_independently_of_port_and_list_order() {
    let mut guest = Fixture::lobby();
    assert_eq!(guest.read().unwrap().iter().flatten().count(), 0);
    for (seat, port, family, track) in [(0, 0, 1, 2), (1, 2, 0, 0), (2, 3, 2, 3), (3, 1, 1, 4)] {
        let index = 6 - port;
        let user = PLAYER + index * 0x200;
        guest.write(MANAGER + 0x58 + seat * 16, index + 1);
        guest.write(user + 0x130, seat);
        guest.write(0x2054 + 0x68 * port, user + 0x174);
        guest.write(user + 0x10, family);
        guest.write(user + 0xc, track);
    }
    let seats = guest.read().unwrap().map(Option::unwrap);
    assert_eq!(seats.map(|user| user.port), [0, 2, 3, 1]);
    assert_eq!(seats[2].family, Family::Vocals);
    assert_eq!(seats[3].track, None);
    guest.write(PLAYER + 5 * 0x200 + 0xc, 1);
    assert_eq!(
        guest.read().unwrap()[3].unwrap().track,
        Some(PerformanceRole::Bass)
    );
    guest.write(MANAGER + 0x58 + 48, 0);
    assert!(guest.read().unwrap()[3].is_none());
}

#[test]
fn corrupt_or_transitional_membership_never_publishes_partial_seats() {
    let mut guest = Fixture::lobby();
    guest.write(MANAGER + 0x58, 1);
    guest.write(0x2054, PLAYER + 0x174);
    assert!(guest.read().is_some());
    for (at, value) in [
        (0xb98, 1),
        (0xb98, 2),
        (0xb98, 4),
        (0xb98, 8),
        (SCREEN + 0x50, SLOTS + 20),
        (SLOTS, u32::MAX),
        (0x330, 1),
        (0x32c, 0),
        (MANAGER + 0x38, USERS + 4),
        (MANAGER + 0x58, 42),
        (MANAGER + 0x68, 1),
        (PLAYER + 0x140, 0),
        (0x2054, 4),
        (PLAYER + 0x1c, 0x02000000),
        (0x2348, 0x01000000),
        (0x20bc, PLAYER + 0x174),
        (PLAYER + 0x200 + 0x16c, 1),
    ] {
        let mut invalid = guest.clone();
        invalid.write(at, value);
        assert!(invalid.read().is_none(), "field {at:x}");
    }
    guest.write(MANAGER + 0x68, 2);
    assert!(guest.read().is_none());
}
