use super::*;
use std::cell::RefCell;
const SYNTH: u32 = 0x1200_0000;
const BUFFER: u32 = 0x1300_0000;

struct SoundGuest {
    vtable: u32,
    allocation: u32,
    reject_play: bool,
    calls: RefCell<Vec<u32>>,
}
impl Guest for SoundGuest {
    fn word(&self, address: u32) -> Option<u32> {
        match address {
            THE_SYNTH => Some(SYNTH),
            SYNTH => Some(self.vtable),
            _ => None,
        }
    }

    fn call(&self, entry: u32, args: [u64; 4]) -> Option<u32> {
        self.calls.borrow_mut().push(entry);
        match entry {
            NEW => Some(self.allocation),
            PLAY_SEQUENCE => {
                assert_eq!(args, [SYNTH.into(), BUFFER.into(), 0, 0]);
                (!self.reject_play).then_some(1)
            }
            DELETE => {
                assert_eq!(args[0], u64::from(BUFFER));
                Some(0)
            }
            _ => None,
        }
    }

    fn initialize(&self, address: u32, bytes: &[u8]) -> bool {
        assert_eq!(address, BUFFER);
        assert!(bytes.starts_with(b"button_toggle_guitar\0"));
        true
    }
}

#[test]
fn invalid_synth_and_bad_allocations_never_dispatch() {
    let mut guest = SoundGuest {
        vtable: 0,
        allocation: 0x1fff_fff0,
        reject_play: false,
        calls: RefCell::default(),
    };
    assert!(Cue::Focus.dispatch(&guest).is_none());
    assert!(guest.calls.take().is_empty());
    guest.vtable = SYNTH_PS3;
    assert!(Cue::Focus.dispatch(&guest).is_none());
    assert_eq!(guest.calls.take(), [NEW]);
    guest.allocation = BUFFER;
    for reject in [false, true] {
        guest.reject_play = reject;
        assert_eq!(Cue::Focus.dispatch(&guest).is_some(), !reject);
        assert_eq!(guest.calls.take(), [NEW, PLAY_SEQUENCE, DELETE]);
    }
}
