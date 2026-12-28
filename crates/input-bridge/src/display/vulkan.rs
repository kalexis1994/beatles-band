//! Only expose settings implemented by the Vulkan backend. Gamescope
//! owns physical output configuration. The present thread owns the panel.
use super::{Anisotropy, Settings, preferences};
use crate::performance_overlay;
use std::cell::Cell;
use std::sync::atomic::{AtomicU32, Ordering};

// Present publishes the saved preference. The draw thread reads it while
// assembling sampler keys and never takes the menu lock.
static FILTER: AtomicU32 = AtomicU32::new(Anisotropy::X4 as u32);

#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn band_vulkan_anisotropy() -> u32 {
    FILTER.load(Ordering::Relaxed)
}

fn publish(settings: Settings) {
    FILTER.store(
        settings.scene_quality.filters().anisotropy as u32,
        Ordering::Relaxed,
    );
    performance_overlay::set_visible(settings.show_performance);
}

thread_local! {
    static INITIALIZED: Cell<bool> = const { Cell::new(false) };
}

#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn band_vulkan_settings(max_anisotropy: u32) {
    if !INITIALIZED.replace(true) {
        let mut settings = preferences::startup_settings();
        settings.scene_quality = settings.scene_quality.for_vulkan(max_anisotropy);
        settings.show_performance = performance_overlay::visible();
        publish(settings);
        let mut input = crate::state();
        input.display.current = settings;
        input.display.available = true;
        input.display.vulkan_max_anisotropy = Some(max_anisotropy);
        input.display.scene_resolution_locked = true;
    }
    let pending = {
        let Ok(input) = crate::INPUT.try_lock() else {
            return;
        };
        let Some(request) = input.display.pending else {
            return;
        };
        request
    };
    let saved = preferences::save(pending);
    if let Err(error) = &saved {
        eprintln!("[display] Cannot save settings: {error}");
    } else {
        publish(pending);
    }
    let mut input = crate::state();
    input.display.pending = None;
    input.display.saved = saved.is_ok();
    input.display.failed = saved.is_err();
    if saved.is_ok() {
        input.display.current = pending;
    }
}
