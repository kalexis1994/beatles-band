use super::*;
use std::cell::Cell;
#[derive(Default)]
struct Mode {
    object_matches: bool,
    node: u32,
    value: u32,
    kind: u32,
    releases: Cell<u32>,
    selections: RefCell<Vec<(u64, u64)>>,
}

impl Guest for Mode {
    fn call(&self, entry: u32, args: [u64; 4]) -> Option<u32> {
        match (entry, args) {
            (0x005c_bc18, [16, 16, 0, 0]) => Some(0x1000_0010),
            (0x005c_e958, [0x1000_0010, 0x00a3_3b40, 0, 0]) => Some(0),
            (0x005c_bd90, [16, 0x1000_0010, 0, 0]) => {
                self.releases.set(self.releases.get() + 1);
                Some(0)
            }
            (SET_GUITAR_FX, [player, target, 0, 0]) => {
                self.selections.borrow_mut().push((player, target));
                Some(0)
            }
            (GET_PROPERTY, [0x21c, 123, 0, 0]) => Some(self.node),
            (NODE_INT, [0x1000_0500, 0, 0, 0]) => Some(self.value),
            _ => None,
        }
    }
    fn word(&self, address: u32) -> Option<u32> {
        match address {
            GAME_MODE => Some(0x200),
            0x200 => Some(0xab3c04),
            0x21c if self.object_matches => Some(0xab3c6c),
            0x1000_0010 => Some(123),
            0x1000_0500 => Some(self.value),
            0x1000_0504 => Some(self.kind),
            _ => None,
        }
    }
    fn initialize(&self, _: u32, _: &[u8]) -> bool {
        false
    }
}

#[test]
fn mode_query_requires_the_expected_object_and_an_explicit_boolean() {
    let mut mode = Mode::default();
    assert_eq!(disabled(&mode), None);
    assert_eq!(mode.releases.get(), 0);
    mode.object_matches = true;
    assert_eq!(disabled(&mode), None);
    mode.node = 0x1000_0500;
    for (value, expected) in [(0, Some(false)), (1, Some(true)), (2, None)] {
        mode.value = value;
        assert_eq!(disabled(&mode), expected);
    }
    assert_eq!(mode.releases.get(), 4);
}

#[test]
fn restore_only_a_boolean_changed_by_this_quickplay_session() {
    let mut guest = Mode {
        object_matches: true,
        node: 0x1000_0500,
        value: 1,
        ..Mode::default()
    };
    let writes = RefCell::new(Vec::new());
    let write = |edit: Property| {
        let (address, bytes) = edit.bytes();
        assert_eq!(address, 0x1000_0500);
        writes
            .borrow_mut()
            .push(u32::from_be_bytes(bytes.try_into().unwrap()));
        true
    };
    let mut session = Session::default();
    session.prepare(&guest, &write);
    guest.value = 0;
    session.prepare(&guest, &write);
    session.leave(&guest, &write);
    session.leave(&guest, &write);
    // The second mode already allows effects.
    session.prepare(&guest, &write);
    session.leave(&guest, &write);
    guest.kind = 1;
    guest.value = 1;
    session.prepare(&guest, &write);
    session.leave(&guest, &write);
    assert_eq!(*writes.borrow(), [0, 1]);
}

fn store(bytes: &mut [u8], offset: usize, value: u32) {
    bytes[offset..offset + 4].copy_from_slice(&value.to_be_bytes());
}

#[test]
fn switches_follow_port_ownership_instead_of_user_order() {
    use super::super::{PAD_TABLE, USER_MANAGER};
    let guest = Mode::default();
    let owner = Cell::new(0x404);
    let bus = Cell::new(0);
    let read = |address: u32, out: &mut [u8]| {
        match address {
            USER_MANAGER => store(out, 0, 0x100),
            0x100 => {
                store(out, 0, 0xab3930);
                store(out, 0x34, 0x200);
                store(out, 0x38, 0x21c);
            }
            0x200 => {
                store(out, 0, 0x400);
                store(out, 4, 0x600);
            }
            PAD_TABLE => {
                store(out, 0x54 + 0x68, 0x774);
                store(out, 0x54 + 2 * 0x68, 0x574);
            }
            0x400 | 0x600 => {
                store(out, 0, 0xab32f4);
                store(out, 12, if address == 0x400 { 1 } else { 2 });
                store(out, 0x10, 1);
                store(out, 0x128, 0xf00);
                store(out, 0x12c, address + 0x400);
                store(out, 0x134, 0xab3400);
                store(out, 0x140, address + 0x134);
            }
            0x52c | 0x72c => store(out, 0, address + 0x400 - 0x12c),
            0x800 | 0xa00 => {
                store(out, 0, 0xab5954);
                store(
                    out,
                    0xc0,
                    if address == 0x800 { owner.get() } else { 0x604 },
                );
                store(out, 0x1f0, bus.get());
                store(out, 0x1f4, 1);
            }
            0xc00 => (),
            _ => return false,
        }
        true
    };
    let memory = Memory(&read);
    let mut session = Session::default();
    let mut pickups = [None; PORT_COUNT];
    pickups[1] = Some(0);
    pickups[2] = Some(3);
    session.route(&guest, &memory, pickups);
    assert!(guest.selections.borrow().is_empty());
    bus.set(0xc00);
    owner.set(0x604);
    session.route(&guest, &memory, pickups);
    assert_eq!(*guest.selections.borrow(), [(0xa00, 0)]);
    owner.set(0x404);
    session.route(&guest, &memory, pickups);
    session.route(&guest, &memory, pickups);
    pickups[1] = None;
    session.route(&guest, &memory, pickups);
    assert_eq!(
        *guest.selections.borrow(),
        [(0xa00, 0), (0x800, 3), (0xa00, 4)]
    );
    assert_eq!(select(&guest, &memory, 0x400, 5), None);
}
