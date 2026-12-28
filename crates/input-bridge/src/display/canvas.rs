//! Startup-only scene allocation. Output mode changes never resize live guest surfaces.
use super::Resolution;

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Canvas {
    width: u32,
    height: u32,
}

const _: () = assert!(size_of::<Canvas>() == 8);

impl Canvas {
    fn select(self, request: Option<&str>, movie_readback: bool) -> Self {
        // The optional movie overlay reads a fixed-size CPU buffer in guest pixels.
        if movie_readback || [self.width, self.height] != Resolution::FullHd.size() {
            return self;
        }
        let [width, height] = match request {
            Some("2560x1440") => Resolution::Qhd.size(),
            Some("3840x2160") => Resolution::Uhd.size(),
            _ => return self,
        };
        Self { width, height }
    }
}

#[cfg(windows)]
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub(super) extern "C" fn band_scene_canvas(width: u32, height: u32, movie_readback: u32) -> Canvas {
    let request = std::env::var("BAND_SCENE_RESOLUTION").ok();
    Canvas { width, height }.select(request.as_deref(), movie_readback != 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GUEST: Canvas = Canvas {
        width: 1920,
        height: 1080,
    };

    #[test]
    fn only_explicit_supported_scene_sizes_change_allocations() {
        for request in [
            None,
            Some(""),
            Some("0x0"),
            Some("1600x900"),
            Some("7680x4320"),
        ] {
            assert_eq!(GUEST.select(request, false), GUEST);
        }
        for (name, width, height) in [("2560x1440", 2560, 1440), ("3840x2160", 3840, 2160)] {
            let canvas = Canvas { width, height };
            assert_eq!(GUEST.select(Some(name), false), canvas);
            assert_eq!(GUEST.select(Some(name), true), GUEST);
            assert_eq!(canvas.select(Some("2560x1440"), false), canvas);
        }
    }
}
