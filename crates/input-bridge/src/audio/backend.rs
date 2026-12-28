//! Only the mixer consumes route changes. Its steady state and the guest
//! microphone playback hook read atomic flags without acquiring the UI lock.
use super::{STARTUP, Settings};
use std::sync::{
    LazyLock, Mutex,
    atomic::{AtomicBool, Ordering},
};

static MONITOR: LazyLock<AtomicBool> = LazyLock::new(|| AtomicBool::new(STARTUP.monitor));
static ROUTE: LazyLock<Mutex<Option<String>>> =
    LazyLock::new(|| Mutex::new(STARTUP.output.clone()));
static CHANGED: AtomicBool = AtomicBool::new(false);
static FALLBACK: AtomicBool = AtomicBool::new(false);

pub(super) fn apply(next: &Settings, current: &Settings) {
    MONITOR.store(next.monitor, Ordering::Relaxed);
    if next.output != current.output || FALLBACK.load(Ordering::Acquire) {
        ROUTE
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone_from(&next.output);
        CHANGED.store(true, Ordering::Release);
    }
}

fn playback_gain(enabled: bool, gain: f64) -> f64 {
    if enabled { gain } else { 0. }
}

// SAFETY: unique C symbols, scalar arguments and return values.
#[unsafe(no_mangle)]
extern "C" fn band_monitor_gain(gain: f64) -> f64 {
    let applied = playback_gain(MONITOR.load(Ordering::Relaxed), gain);
    if gain > 0. && crate::local_lobby::trace_enabled() {
        static FIRST_GAIN: std::sync::Once = std::sync::Once::new();
        FIRST_GAIN.call_once(|| {
            eprintln!("[audio] Microphone playback gain: guest={gain} applied={applied}")
        });
    }
    applied
}

#[unsafe(no_mangle)]
extern "C" fn band_output_fallback(active: i32) {
    FALLBACK.store(active != 0, Ordering::Release);
}

fn retry_due(last: Option<std::time::Instant>, now: std::time::Instant) -> bool {
    last.is_none_or(|t| now.saturating_duration_since(t) >= std::time::Duration::from_secs(2))
}

/// The mixer owns the retry deadline. No clock, device or UI access on
/// healthy blocks. An explicit user request bypasses reconnect throttling.
#[unsafe(no_mangle)]
extern "C" fn band_reopen_output(lost: i32) -> i32 {
    thread_local! {
        static LAST: std::cell::Cell<Option<std::time::Instant>> = const {std::cell::Cell::new(None)};
    }
    let requested = CHANGED.load(Ordering::Acquire) && CHANGED.swap(false, Ordering::Acquire);
    if !requested && lost == 0 {
        return 0;
    }
    let now = std::time::Instant::now();
    if !requested && !retry_due(LAST.get(), now) {
        return 0;
    }
    LAST.set(Some(now));
    1
}

#[cfg(windows)]
type Unit = u16;
#[cfg(not(windows))]
type Unit = u8;

fn encode(id: &str, buffer: &mut [Unit]) -> bool {
    if id.is_empty() || id.contains('\0') {
        return false;
    }
    #[cfg(windows)]
    let units = id.encode_utf16();
    #[cfg(not(windows))]
    let units = id.bytes();
    let mut destination = buffer.iter_mut();
    for unit in units.chain([0]) {
        let Some(next) = destination.next() else {
            return false;
        };
        *next = unit;
    }
    true
}

/// The backend lends an aligned writable buffer of capacity code units
/// (including the terminator). A zero result selects the system default.
#[unsafe(no_mangle)]
unsafe extern "C" fn band_output_key(buffer: *mut Unit, capacity: u32) -> i32 {
    if buffer.is_null() || !(1..=4096).contains(&capacity) {
        return 0;
    }
    // SAFETY: the caller owns this fixed-size array for the duration of the call.
    let destination = unsafe { std::slice::from_raw_parts_mut(buffer, capacity as usize) };
    let route = ROUTE
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    i32::from(route.as_deref().is_some_and(|id| encode(id, destination)))
}

#[cfg(all(target_os = "linux", not(test)))]
pub(super) fn sdl_outputs() -> Vec<(String, String)> {
    unsafe extern "C" {
        fn SDL_GetNumAudioDevices(capture: i32) -> i32;
        fn SDL_GetAudioDeviceName(index: i32, capture: i32) -> *const std::ffi::c_char;
    }
    // SAFETY: the runtime initializes SDL2 audio before Options opens. Copy
    // SDL's borrowed name before the next query and never free it ourselves.
    (0..unsafe { SDL_GetNumAudioDevices(0) })
        .filter_map(|index| unsafe {
            let name = SDL_GetAudioDeviceName(index, 0);
            if name.is_null() {
                return None;
            }
            let name = std::ffi::CStr::from_ptr(name).to_str().ok()?.to_owned();
            Some((name.clone(), name))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mute_only_at_the_monitor_gain_preserves_guest_mute() {
        assert_eq!(playback_gain(false, 0.8), 0.);
        assert_eq!(playback_gain(true, 0.), 0.);
        assert_eq!(playback_gain(true, 0.8), 0.8);
    }
    #[test]
    fn device_loss_does_not_open_an_endpoint_on_every_block() {
        let now = std::time::Instant::now();
        assert!(retry_due(None, now));
        assert!(!retry_due(
            Some(now),
            now + std::time::Duration::from_millis(1999)
        ));
        assert!(retry_due(
            Some(now),
            now + std::time::Duration::from_secs(2)
        ));
    }
    #[test]
    fn output_key_includes_terminator_and_rejects_truncation() {
        let mut buffer = [1; 4];
        assert!(!encode("1234", &mut buffer));
        assert!(!encode("a\0b", &mut buffer));
        assert!(encode("123", &mut buffer));
        assert_eq!(buffer, [49, 50, 51, 0]);
    }
}
