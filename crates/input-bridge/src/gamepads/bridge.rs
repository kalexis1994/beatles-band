//! C ABI for native/desktop_ports.c. A negative result selects the SDK
//! fallback only when the whole subsystem is unavailable.
use super::{GAMEPADS, Gamepads, sdl};

#[derive(Default)]
#[repr(C)]
pub(super) struct Report {
    pub status: i32,
    pub buttons: u16,
    pub triggers: [u8; 2],
    pub sticks: [i16; 4],
}
const _: () = assert!(std::mem::size_of::<Report>() == 16);

// SAFETY: the desktop entry point calls these exports on the main thread
// before and after running the SDK. All four exports exchange values only.
#[unsafe(no_mangle)]
pub extern "C" fn band_start_gamepads() {
    if let Ok(mut pads) = GAMEPADS.lock()
        && pads.is_none()
        && sdl::start()
    {
        let requested = std::env::var("BAND_VIRTUAL_GUITARS").unwrap_or_default();
        let models = super::emulation::configuration(&requested).unwrap_or_else(|reason| {
            eprintln!("[guitar] Ignoring BAND_VIRTUAL_GUITARS: {reason}");
            Vec::new()
        });
        let mut gamepads = Gamepads::with_guitars(&models);
        gamepads.guitar_profiles = super::generic_guitar::Profiles::load();
        gamepads.refresh();
        *pads = Some(gamepads);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn band_stop_gamepads() {
    if let Ok(mut pads) = GAMEPADS.lock()
        && pads.is_some()
    {
        *pads = None;
        sdl::stop();
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn band_read_gamepad(slot: u32) -> Report {
    if slot as usize >= super::CAPACITY {
        return Report::default();
    }
    let Ok(mut guard) = GAMEPADS.lock() else {
        return Report::default();
    };
    let Some(pads) = guard.as_mut() else {
        return Report {
            status: -1,
            ..Default::default()
        };
    };
    pads.refresh();
    let index = slot as usize;
    if pads.midi[index].is_some()
        || pads.slots[index]
            .as_ref()
            .is_some_and(|pad| Some(pad.id) == pads.learning_instance())
    {
        return Report {
            status: 1,
            ..Default::default()
        };
    }
    pads.slots
        .get(slot as usize)
        .and_then(Option::as_ref)
        .and_then(sdl::Controller::read)
        .unwrap_or_default()
}

#[unsafe(no_mangle)]
pub extern "C" fn band_rumble_gamepad(slot: u32, low: u16, high: u16) -> i32 {
    if slot as usize >= super::CAPACITY {
        return 0;
    }
    let Ok(guard) = GAMEPADS.lock() else { return 0 };
    let Some(pads) = guard.as_ref() else {
        return -1;
    };
    i32::from(
        pads.slots
            .get(slot as usize)
            .and_then(Option::as_ref)
            .is_some_and(|pad| pad.rumble(low, high)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_slots_never_reach_a_physical_backend() {
        for slot in [super::super::CAPACITY as u32, u32::MAX] {
            assert_eq!(band_read_gamepad(slot).status, 0);
            assert_eq!(band_rumble_gamepad(slot, 0, 0), 0);
        }
    }
}
