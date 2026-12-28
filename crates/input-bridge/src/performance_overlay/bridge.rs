use super::{Mode, PANEL};
use std::time::Instant;

#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct Display {
    pub video_bytes: u64,
    pub width: u32,
    pub height: u32,
    pub pipelines: u32,
    pub hdr: u32,
    pub vsync: u32,
    pub reserved: u32,
}

#[repr(C)]
#[derive(Default)]
pub struct Bounds {
    left: u32,
    top: u32,
    width: u32,
    height: u32,
}

#[unsafe(no_mangle)]
pub extern "C" fn band_performance_active() -> bool {
    PANEL.with_borrow(|panel| panel.settings.mode != Mode::Off)
}

#[unsafe(no_mangle)]
pub extern "C" fn band_performance_presented(draws: u32, wait_ms: f32) {
    PANEL.with_borrow_mut(|panel| {
        if panel.settings.mode != Mode::Off {
            panel.history.present(Instant::now(), wait_ms, draws);
        }
    });
}

/// # Safety
/// The command list provides a disjoint writable upload range of capacity
/// bytes. The address is borrowed only during this copy.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn band_performance_pixels(
    frame: Display,
    destination: *mut u8,
    capacity: u32,
) -> Bounds {
    if destination.is_null() || frame.width == 0 || frame.height == 0 {
        return Bounds::default();
    }
    PANEL.with_borrow_mut(|panel| {
        if panel.settings.mode == Mode::Off {
            return Bounds::default();
        }
        panel.refresh(frame);
        let output = [frame.width, frame.height];
        let Some(image) = &panel.image else {
            return Bounds::default();
        };
        let Some(bytes) = upload_bytes(image, output, capacity) else {
            return Bounds::default();
        };
        let width = image.pixels.width();
        let height = image.pixels.height();
        let [left, top] = panel.settings.origin(output, [width, height]);
        // SAFETY: the complete raster fits the exclusive upload range.
        unsafe {
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), destination, bytes.len());
        }
        Bounds {
            left,
            top,
            width,
            height,
        }
    })
}

fn upload_bytes(image: &super::Image, output: [u32; 2], capacity: u32) -> Option<&[u8]> {
    let bytes = image.pixels.data();
    (image.output == output && bytes.len() <= capacity as usize).then_some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upload_requires_matching_surface_and_complete_raster() {
        assert_eq!(size_of::<Display>(), 32);
        assert_eq!(size_of::<Bounds>(), 16);
        let image = super::super::Image {
            output: [1920, 1080],
            mode: Mode::Full,
            pixels: resvg::tiny_skia::Pixmap::new(2, 3).unwrap(),
        };
        assert!(upload_bytes(&image, [1280, 720], 24).is_none());
        assert!(upload_bytes(&image, image.output, 23).is_none());
        assert_eq!(upload_bytes(&image, image.output, 24).unwrap().len(), 24);
    }
}
