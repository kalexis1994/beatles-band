//! SPURS stores each flag's bits in its own 128-byte guest line. Host locks
//! only serialize accesses and wake sleepers. Sharing a lock may produce
//! a spurious wake, so every waiter must recheck its own guest predicate.
use std::sync::Once;

/// The SDK installs one process-wide commit hook. Publish initialized
/// native synchronization objects before any thread starts waiting.
#[unsafe(no_mangle)]
pub extern "C" fn band_event_flag_lock(
    address: u32,
    count: u32,
    initialize: extern "C" fn(),
) -> u32 {
    static INITIALIZED: Once = Once::new();
    INITIALIZED.call_once(|| initialize());
    lock_index(address, count)
}

fn lock_index(address: u32, count: u32) -> u32 {
    let line = address >> 7;
    // Fold high bits so flags at identical offsets in separate allocations
    // do not all contend on the same lock.
    (line ^ (line >> 8) ^ (line >> 16))
        .checked_rem(count)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn thousands_of_guest_lines_share_stable_locks_without_exhaustion() {
        static STARTS: AtomicUsize = AtomicUsize::new(0);
        extern "C" fn initialize() {
            STARTS.fetch_add(1, Ordering::Relaxed);
        }
        std::thread::scope(|scope| {
            for worker in 0..4 {
                scope.spawn(move || {
                    for line in 0..4096 {
                        let address = 0x1500_0000 + line * 128;
                        let slot = band_event_flag_lock(address, 64, initialize);
                        assert!(slot < 64);
                        assert_eq!(slot, lock_index(address + worker * 32, 64));
                    }
                });
            }
        });
        assert_eq!(STARTS.load(Ordering::Relaxed), 1);
        assert_eq!(lock_index(u32::MAX, 64), lock_index(0xffff_ff80, 64));
    }
}
