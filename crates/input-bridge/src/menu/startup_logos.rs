//! Both disc editions publish the boot worker in the same global slot.
//! Its constructor sets a per-logo minimum in milliseconds at offset 4.
//! The guest still performs its own loading, synchronization and cleanup.
use crate::state;

const ACTIVE_WORKER: u32 = 0x00c1_4534;
const WORKER_VTABLE: u32 = 0x00af_fcf0;
const MAIN_STACK: std::ops::Range<u32> = 0x0fe0_0000..0x0ff0_0000;

fn delay_address(mut read: impl FnMut(u32) -> Option<u32>) -> Option<u32> {
    let worker = read(ACTIVE_WORKER)?;
    if !worker.is_multiple_of(4)
        || !MAIN_STACK.contains(&worker)
        || !MAIN_STACK.contains(&(worker + 0x97))
        || read(worker)? != WORKER_VTABLE
        || !matches!(read(worker + 4)?, 1..=60_000)
        || read(ACTIVE_WORKER)? != worker
    {
        return None;
    }
    Some(worker + 4)
}

// SAFETY: frame_poll owns the polling loop. No guest pointer is dereferenced
// here. Platform-checked copies transfer only individual big-endian words.
#[unsafe(no_mangle)]
pub extern "C" fn band_poll_startup_logos(base: *mut u8) -> bool {
    if base.is_null() {
        return false;
    }
    if !state().intro.polling_logos() {
        return true;
    }
    let read = |address: u32| {
        let mut bytes = [0; 4];
        super::read_mapped(base.wrapping_add(address as usize), &mut bytes)
            .then(|| u32::from_be_bytes(bytes))
    };
    let Some(address) = delay_address(read) else {
        return false;
    };
    #[cfg(windows)]
    let start = crate::gamepads::start_pressed();
    #[cfg(not(windows))]
    let start = false;
    if !state().intro.logos(start) || delay_address(read) != Some(address) {
        return false;
    }
    let destination = base.wrapping_add(address as usize);
    #[cfg(windows)]
    let written = super::write_windows(destination, &[0; 4]);
    #[cfg(target_os = "linux")]
    let written = super::linux_guest_copy::write(destination, &[0; 4]);
    if !written {
        eprintln!("[intro] Cannot shorten the logo timer, keeping native timing");
    }
    true
}

#[cfg(target_os = "linux")]
#[unsafe(no_mangle)]
pub extern "C" fn band_skip_startup_media() -> bool {
    state().intro.skip_once()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_live_worker_on_the_main_stack_owns_the_timer() {
        for worker in [0x0fef_f100, 0x0fef_e000] {
            let read = |addr| match addr {
                ACTIVE_WORKER => Some(worker),
                a if a == worker => Some(WORKER_VTABLE),
                a if a == worker + 4 => Some(2000),
                _ => None,
            };
            assert_eq!(delay_address(read), Some(worker + 4));
            for field in [ACTIVE_WORKER, worker, worker + 4] {
                assert_eq!(
                    delay_address(|a| if a == field { Some(u32::MAX) } else { read(a) }),
                    None
                );
            }
            let mut seen = false;
            assert_eq!(
                delay_address(|a| {
                    if a == ACTIVE_WORKER && std::mem::replace(&mut seen, true) {
                        return Some(0);
                    }
                    read(a)
                }),
                None
            );
        }
    }
}
