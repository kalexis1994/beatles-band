//! Synchronous renderer ABI. The renderer applies a copied request between
//! frames and acknowledges it before the next poll. No window call takes the
//! input lock and no borrowed address survives a call.
#![allow(unsafe_code)]
use super::preferences::save;

#[repr(C)]
#[derive(Default)]
pub(crate) struct Request {
    width: u32,
    height: u32,
    fullscreen: u32,
    hdr: u32,
    vsync: u32,
    anisotropy: u32,
    scene_filters: [f32; 3],
    reconstruction: u32,
    scaling_profile: u32,
}

const _: () = assert!(size_of::<Request>() == 44);

#[unsafe(no_mangle)]
pub extern "C" fn band_display_request(startup: u32, hdr_available: u32, support: u32) -> Request {
    if startup != 0 {
        // Canvas selection and provider setup must use a single settings snapshot.
        let mut input = crate::state();
        let mut saved = input.display.pending.take().unwrap_or_default();
        saved.show_performance = crate::performance_overlay::visible();
        saved.hdr &= hdr_available != 0;
        input.display.reconstruction_support = support;
        if !saved.reconstruction.supported(support) {
            eprintln!(
                "[display] Requested reconstruction provider unavailable, using native scene"
            );
            saved.reconstruction = super::Reconstruction::Off;
        }
        input.display.available = true;
        input.display.hdr_available = hdr_available != 0;
        input.display.pending = Some(saved);
    }
    let Ok(input) = crate::INPUT.try_lock() else {
        return Request::default();
    };
    let Some(request) = input.display.pending else {
        return Request::default();
    };
    let [width, height] = request.resolution.size();
    Request {
        width,
        height,
        fullscreen: request.fullscreen.into(),
        hdr: request.hdr.into(),
        vsync: request.vsync.into(),
        anisotropy: request.scene_quality.filters().anisotropy as u32,
        reconstruction: request.reconstruction as u32,
        scaling_profile: request.scaling_profile as u32,
        scene_filters: request.scene_quality.filters().shader_controls(),
    }
}

/// A dispatch can fail after a provider has passed the startup probe.
/// Preserve the file so a driver change can recover on the next launch.
#[unsafe(no_mangle)]
pub extern "C" fn band_reconstruction_failed(provider: u32) {
    let mut input = crate::state();
    let display = &mut input.display;
    display.reconstruction_support &= !provider;
    display.current.reconstruction = super::Reconstruction::Off;
    display.saved = false;
    display.failed = true;
}

#[unsafe(no_mangle)]
pub extern "C" fn band_display_result(startup: u32, success: u32, hdr_available: u32) {
    let (settings, previous_scene) = {
        let mut input = crate::state();
        let display = &mut input.display;
        display.hdr_available = hdr_available != 0;
        let Some(settings) = display.pending.take() else {
            return;
        };
        display.failed = success == 0;
        display.saved = !display.failed && startup == 0;
        if display.failed {
            eprintln!("[display] Cannot apply requested output");
            return;
        }
        let previous_scene = display.current.scene_resolution;
        display.current = settings;
        (settings, previous_scene)
    };
    crate::performance_overlay::set_visible(settings.show_performance);
    if startup == 0
        && let Err(error) = save(settings)
    {
        eprintln!("[display] Cannot save settings: {error}");
        // Live output edits succeeded, but the next launch will still use the old canvas.
        let mut input = crate::state();
        input.display.current.scene_resolution = previous_scene;
        input.display.saved = false;
        input.display.failed = true;
    }
}
