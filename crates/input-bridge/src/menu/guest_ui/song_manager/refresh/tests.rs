use super::*;
use std::cell::{Cell, RefCell};

#[derive(Default)]
struct ContentGuest {
    phase: Cell<u32>,
    messages: RefCell<Vec<u32>>,
    allocation: Cell<u32>,
    releases: Cell<u32>,
    ignore_start: bool,
}

const SCRATCH: u32 = 0x1000_0000;
const ARRAY: u32 = SCRATCH + 16;
const NODES: u32 = ARRAY + 16;

impl Guest for ContentGuest {
    fn word(&self, address: u32) -> Option<u32> {
        match address {
            MANAGER => Some(VTABLE),
            PHASE => Some(self.phase.get()),
            SCRATCH => Some(77),
            ARRAY => Some(NODES),
            a if a == ARRAY + 8 => Some(0x20001),
            _ => None,
        }
    }

    fn initialize(&self, address: u32, bytes: &[u8]) -> bool {
        matches!((address, bytes), (a, v) if
            (a == SCRATCH + 4 && v == ARRAY.to_be_bytes()) ||
            (a == NODES + 8 && v == 77u32.to_be_bytes()) ||
            (a == NODES + 12 && v == 5u32.to_be_bytes()))
    }

    fn call(&self, entry: u32, args: [u64; 4]) -> Option<u32> {
        match entry {
            0x005c_bc18 => {
                let next = self.allocation.get();
                self.allocation.set(next + 1);
                return Some(if next.is_multiple_of(2) {
                    SCRATCH
                } else {
                    ARRAY
                });
            }
            0x005c_e958 => self.messages.borrow_mut().push(args[1] as u32),
            HANDLE => {
                assert_eq!(
                    args,
                    [(SCRATCH + 8).into(), MANAGER.into(), ARRAY.into(), 0]
                );
                if !self.ignore_start && self.messages.borrow().last() == Some(&START_REFRESH) {
                    self.phase.set(3);
                }
            }
            0x007d_2640 => self.releases.set(self.releases.get() + 1),
            _ => {}
        }
        Some(0)
    }
}

#[test]
fn sends_one_notification_and_waits_for_the_native_callbacks() {
    let guest = ContentGuest::default();
    guest.phase.set(COMPLETE);
    let (sender, receiver) = mpsc::channel();
    let mut refresh = Refresh::Preparing(receiver);
    let entries = Arc::default();
    let now = Instant::now();
    assert!(matches!(refresh.poll(&guest, &entries), Progress::Pending));
    assert!(guest.messages.borrow().is_empty());
    sender.send(Some(Report::new())).unwrap();
    assert!(matches!(
        refresh.advance(&guest, &entries, now),
        Some(Progress::Pending)
    ));
    assert_eq!(*guest.messages.borrow(), [STORAGE_CHANGED, START_REFRESH]);
    assert_eq!(guest.releases.get(), 2);
    for phase in [3, 4, 5] {
        guest.phase.set(phase);
        assert!(matches!(refresh.poll(&guest, &entries), Progress::Pending));
    }
    assert!(
        refresh
            .advance(&guest, &entries, now + Duration::from_secs(30))
            .is_none()
    );
    guest.phase.set(COMPLETE);
    assert!(matches!(
        refresh.poll(&guest, &entries),
        Progress::Complete(_)
    ));
    assert_eq!(guest.messages.borrow().len(), 2);
}

#[test]
fn busy_unrecognized_and_ignored_scans_cannot_report_success() {
    let guest = ContentGuest {
        ignore_start: true,
        ..Default::default()
    };
    for phase in [0, 2, 3, 4, 5, 6, u32::MAX] {
        guest.phase.set(phase);
        assert!(rescan(&guest).is_none());
    }
    assert!(guest.messages.borrow().is_empty());
    guest.phase.set(COMPLETE);
    assert!(rescan(&guest).is_none());
    assert_eq!(guest.releases.get(), 2);
    assert!(readable(MANAGER, 4) && readable(PHASE, 4));
    assert!(!readable(MANAGER + 4, 4) && !readable(PHASE, 8));
}
