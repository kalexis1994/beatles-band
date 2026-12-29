//! Take one display snapshot for window creation, scene allocation and presentation.
use super::Resolution;
use serde::{Deserialize, Serialize};

/// Only resolutions with a full-size guest grid can use this allocation path.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub(crate) enum SceneResolution {
    #[default]
    #[serde(rename = "1920x1080")]
    FullHd,
    #[serde(rename = "2560x1440")]
    Qhd,
    #[serde(rename = "3840x2160")]
    Uhd,
}

impl SceneResolution {
    pub fn size(self) -> [u32; 2] {
        match self {
            Self::FullHd => Resolution::FullHd,
            Self::Qhd => Resolution::Qhd,
            Self::Uhd => Resolution::Uhd,
        }
        .size()
    }

    pub(super) fn cycle(self, forward: bool) -> Self {
        use SceneResolution::*;
        match (self, forward) {
            (FullHd, true) | (Uhd, false) => Qhd,
            (Qhd, true) | (FullHd, false) => Uhd,
            (Uhd, true) | (Qhd, false) => FullHd,
        }
    }
}

#[cfg(any(windows, test))]
#[repr(C)]
#[derive(Debug, PartialEq, Eq)]
pub(super) struct StartupWindow {
    width: u32,
    height: u32,
    fullscreen: u32,
}

#[cfg(any(windows, test))]
const _: () = assert!(size_of::<StartupWindow>() == 12);

#[cfg(any(windows, test))]
impl From<super::Settings> for StartupWindow {
    fn from(settings: super::Settings) -> Self {
        let [width, height] = settings.resolution.size();
        Self {
            width,
            height,
            fullscreen: u32::from(settings.fullscreen),
        }
    }
}

#[cfg(windows)]
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub(super) extern "C" fn band_startup_window() -> StartupWindow {
    let saved = super::preferences::startup_settings();
    crate::state().display.pending = Some(saved);
    saved.into()
}

#[cfg(any(windows, test))]
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Canvas {
    width: u32,
    height: u32,
}

#[cfg(any(windows, test))]
const _: () = assert!(size_of::<Canvas>() == 8);

#[cfg(any(windows, test))]
impl Canvas {
    fn select(
        self,
        saved: SceneResolution,
        request: Option<&str>,
        movie_readback: bool,
    ) -> (Self, bool) {
        // The optional movie overlay reads a fixed-size CPU buffer in guest pixels.
        if movie_readback || [self.width, self.height] != Resolution::FullHd.size() {
            return (self, true);
        }
        let choice = match request {
            None => saved,
            Some("2560x1440") => SceneResolution::Qhd,
            Some("3840x2160") => SceneResolution::Uhd,
            Some(_) => SceneResolution::FullHd,
        };
        let [width, height] = choice.size();
        (Self { width, height }, request.is_some())
    }
}

#[cfg(windows)]
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub(super) extern "C" fn band_scene_canvas(width: u32, height: u32, movie_readback: u32) -> Canvas {
    let request = std::env::var("BAND_SCENE_RESOLUTION").ok();
    let pending = crate::state().display.pending;
    let saved = pending.unwrap_or_else(super::preferences::startup_settings);
    let (canvas, locked) = Canvas { width, height }.select(
        saved.scene_resolution,
        request.as_deref(),
        movie_readback != 0,
    );
    let mut input = crate::state();
    input.display.scene_resolution_locked = locked;
    input.display.active_scene_resolution = saved.scene_resolution;
    input.display.pending = Some(saved);
    canvas
}

#[cfg(test)]
mod tests {
    use super::{Canvas, SceneResolution::*};

    #[test]
    fn startup_uses_output_resolution_independently_of_scene_allocation() {
        use super::StartupWindow;
        for fullscreen in [true, false] {
            let settings = crate::display::Settings {
                fullscreen,
                resolution: super::Resolution::Hd,
                scene_resolution: Uhd,
                ..Default::default()
            };
            assert_eq!(
                StartupWindow::from(settings),
                StartupWindow {
                    width: 1280,
                    height: 720,
                    fullscreen: u32::from(fullscreen)
                }
            );
        }
    }

    const GUEST: Canvas = Canvas {
        width: 1920,
        height: 1080,
    };
    const QHD: Canvas = Canvas {
        width: 2560,
        height: 1440,
    };
    const UHD: Canvas = Canvas {
        width: 3840,
        height: 2160,
    };

    #[test]
    fn saved_canvas_applies_unless_the_host_requires_a_fixed_grid() {
        assert_eq!(GUEST.select(FullHd, None, false), (GUEST, false));
        assert_eq!(GUEST.select(Qhd, None, false), (QHD, false));
        assert_eq!(GUEST.select(Uhd, None, false), (UHD, false));
        assert_eq!(GUEST.select(Uhd, None, true), (GUEST, true));
        assert_eq!(QHD.select(Uhd, None, false), (QHD, true));
    }

    #[test]
    fn diagnostic_override_is_temporary_and_rejects_unsupported_sizes() {
        for request in ["", "0x0", "1600x900", "7680x4320", "1920x1080"] {
            assert_eq!(GUEST.select(Uhd, Some(request), false), (GUEST, true));
        }
        for (name, canvas) in [("2560x1440", QHD), ("3840x2160", UHD)] {
            assert_eq!(GUEST.select(FullHd, Some(name), false), (canvas, true));
            assert_eq!(GUEST.select(FullHd, Some(name), true), (GUEST, true));
        }
    }
}
