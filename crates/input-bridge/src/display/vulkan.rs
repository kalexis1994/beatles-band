//! Only expose settings implemented by the Vulkan backend. Gamescope
//! owns physical output configuration. The present thread owns the panel.
use super::preferences;
use crate::performance_overlay;
use std::cell::Cell;

thread_local! {
    static INITIALIZED: Cell<bool> = const { Cell::new(false) };
}

#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn band_vulkan_settings() {
    if !INITIALIZED.replace(true) {
        let mut settings = preferences::startup_settings();
        settings.show_performance = performance_overlay::visible();
        let mut input = crate::state();
        input.display.current = settings;
        input.display.available = true;
        input.display.pacing_only = true;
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
        performance_overlay::set_visible(pending.show_performance);
    }
    let mut input = crate::state();
    input.display.pending = None;
    input.display.saved = saved.is_ok();
    input.display.failed = saved.is_err();
    if saved.is_ok() {
        input.display.current = pending;
    }
}
