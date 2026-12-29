//! Synchronous renderer ABI. The renderer applies a copied request between
//! frames and acknowledges it before the next poll. No window call takes the
//! input lock and no borrowed address survives a call.
#![allow(unsafe_code)]
use super::{Display, Reconstruction, Settings, preferences::save};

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

impl Display {
    /// The pipeline planner reads the same pending request that DXGI will
    /// apply after warmup. A capability fallback only affects this session.
    fn resolve_startup(
        &mut self,
        hdr_available: bool,
        support: u32,
        show_performance: bool,
    ) -> Settings {
        let mut output = self.pending.unwrap_or_default();
        output.show_performance = show_performance;
        output.hdr &= hdr_available;
        self.deferred_reconstruction = (support == 0).then_some(output.reconstruction);
        if !output.reconstruction.supported(support) {
            output.reconstruction = Reconstruction::Off;
        }
        self.reconstruction_support = support;
        self.available = true;
        self.hdr_available = hdr_available;
        self.pending = Some(output);
        output
    }

    /// An unavailable setting cannot be edited. Preserve it across unrelated
    /// graphics changes without sending it to the renderer.
    pub(super) fn for_storage(&self, active: Settings) -> Settings {
        Settings {
            reconstruction: self
                .deferred_reconstruction
                .unwrap_or(active.reconstruction),
            ..active
        }
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn band_startup_output(hdr_available: u32, support: u32) -> Request {
    let mut input = crate::state();
    let display = &mut input.display;
    let requested = display.pending.unwrap_or_default();
    let output = display.resolve_startup(
        hdr_available != 0,
        support,
        crate::performance_overlay::visible(),
    );
    if requested.reconstruction != output.reconstruction || requested.hdr != output.hdr {
        eprintln!(
            "[display] Startup fallback from {:?} hdr={} to {:?} hdr={}",
            requested.reconstruction, requested.hdr, output.reconstruction, output.hdr
        );
    }
    request_for(output)
}

#[unsafe(no_mangle)]
pub extern "C" fn band_display_request() -> Request {
    super::preferences::next_request()
        .map(request_for)
        .unwrap_or_default()
}

fn request_for(request: Settings) -> Request {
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
    if display.current.reconstruction as u32 == provider {
        display.current.reconstruction = super::Reconstruction::Off;
    }
    display.decide(super::Decision::Revert, std::time::Instant::now());
    display.saved = false;
    display.failed = true;
}

#[unsafe(no_mangle)]
pub extern "C" fn band_display_result(startup: u32, success: u32, hdr_available: u32) {
    let (settings, previous_scene) = {
        let mut input = crate::state();
        let display = &mut input.display;
        display.hdr_available = hdr_available != 0;
        if success == 0 {
            eprintln!("[display] Cannot apply requested output");
        }
        let Some(settings) = display.acknowledge(success != 0, std::time::Instant::now()) else {
            return;
        };
        display.saved = startup == 0;
        let previous_scene = display.current.scene_resolution;
        display.current = settings;
        (display.for_storage(settings), previous_scene)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn warmup_and_presentation_share_the_supported_output() {
        use Reconstruction::{Dlss, Fsr, Off};
        for (requested, support, hdr_available, expected) in [
            (Dlss, 0, true, Off),
            (Dlss, 2, false, Off),
            (Fsr, 1, true, Off),
            (Dlss, 1, false, Dlss),
            (Fsr, 3, true, Fsr),
            (Off, 3, false, Off),
        ] {
            let saved = Settings {
                reconstruction: requested,
                hdr: true,
                fullscreen: true,
                ..Settings::default()
            };
            let mut display = Display {
                pending: Some(saved),
                ..Display::default()
            };
            let output = display.resolve_startup(hdr_available, support, true);
            assert_eq!(
                display.pending,
                Some(Settings {
                    reconstruction: expected,
                    hdr: hdr_available,
                    show_performance: true,
                    ..saved
                })
            );
            assert_eq!(display.pending, Some(output));
            let edited = Settings {
                fullscreen: false,
                ..output
            };
            let persisted = display.for_storage(edited);
            assert!(!persisted.fullscreen);
            assert_eq!(
                persisted.reconstruction,
                if support == 0 { requested } else { expected }
            );
            let request = request_for(output);
            assert_eq!(request.reconstruction, expected as u32);
            assert_eq!(request.hdr, u32::from(hdr_available));
            assert_eq!(display.current, Settings::default());
        }
    }
}
