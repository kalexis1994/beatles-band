use input_prompts::cursor;
use resvg::{tiny_skia, usvg};

pub(crate) fn ui_fonts() -> usvg::Options<'static> {
    let mut options = usvg::Options::default();
    if let Some(root) = std::env::var_os("WINDIR") {
        let directory = std::path::PathBuf::from(root).join("Fonts");
        for font in ["ariblk.ttf", "arialbd.ttf", "arial.ttf"] {
            if let Ok(bytes) = std::fs::read(directory.join(font)) {
                options.fontdb_mut().load_font_data(bytes);
            }
        }
    }
    #[cfg(target_os = "linux")]
    {
        for path in [
            "/usr/share/fonts/TTF/DejaVuSans-Bold.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
        ] {
            if let Ok(bytes) = std::fs::read(path) {
                options.fontdb_mut().load_font_data(bytes);
                break;
            }
        }
        // usvg ends an explicit SVG family list with the database serif
        // fallback. The default option alone only covers unstyled text.
        options.fontdb_mut().set_serif_family("DejaVu Sans");
        options.fontdb_mut().set_sans_serif_family("DejaVu Sans");
        options.font_family = "DejaVu Sans".into();
    }
    #[cfg(not(target_os = "linux"))]
    {
        options.font_family = "Arial".into();
    }
    options
}

fn raster(source: &str, width: u32, height: u32) -> Option<tiny_skia::Pixmap> {
    let tree = usvg::Tree::from_str(source, &usvg::Options::default()).ok()?;
    let mut pixels = tiny_skia::Pixmap::new(width, height)?;
    let scale = tiny_skia::Transform::from_scale(
        width as f32 / tree.size().width(),
        height as f32 / tree.size().height(),
    );
    resvg::render(&tree, scale, &mut pixels.as_mut());
    Some(pixels)
}

/// Render the pointer into a Windows DIB.
///
/// # Safety
/// Caller exclusively owns the output DIB with at least capacity writable bytes.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn band_cursor_bgra(
    width: u32,
    height: u32,
    output: *mut u8,
    capacity: usize,
    frame: u32,
) -> bool {
    if output.is_null() || !(1..=4096).contains(&width) || !(1..=512).contains(&height) {
        return false;
    }
    let size = (width * height * 4) as usize;
    if size > capacity || !(1..=8).contains(&frame) {
        return false;
    }
    let Some(image) = raster(cursor::POINTER, width, height) else {
        return false;
    };
    // SAFETY: the caller provides exclusive DIB storage, validated length above.
    let bytes = unsafe { std::slice::from_raw_parts_mut(output, size) };
    bytes.copy_from_slice(image.data());
    for p in bytes.as_chunks_mut::<4>().0 {
        p.swap(0, 2);
        // The DIB is premultiplied. Fade the color and alpha together.
        for channel in p {
            *channel = ((u32::from(*channel) * frame + 4) / 8) as u8;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_glyphs_render_without_fonts() {
        for (name, glyph) in input_prompts::glyphs::collection() {
            let visible = raster(&glyph.svg(), glyph.width, 64)
                .is_some_and(|pix| pix.pixels().iter().any(|p| p.alpha() > 0));
            assert!(visible, "{name}");
        }
    }

    #[test]
    fn mouse_button_fill_reaches_the_outline_and_respects_the_wheel() {
        use input_prompts::glyphs::mouse;

        for size in [32, 64, 128] {
            let left = raster(&mouse("LEFT").svg(), size, size).unwrap();
            let right = raster(&mouse("RIGHT").svg(), size, size).unwrap();
            let middle = raster(&mouse("MIDDLE").svg(), size, size).unwrap();
            let center = size / 2;
            for y in size / 4..center {
                assert!(middle.pixel(center, y).unwrap().red() > 200);
                assert!(left.pixel(center, y).unwrap().red() < 40);
                assert!(right.pixel(center, y).unwrap().red() < 40);
            }
            for y in 0..size / 2 {
                for x in 0..size / 2 {
                    let inactive = right.pixel(x, y).unwrap();
                    let active = left.pixel(x, y).unwrap();
                    let mirrored = right.pixel(size - 1 - x, y).unwrap();
                    // Every ivory pixel on this side belongs to the button.
                    if inactive.green() > 230 {
                        for pixel in [active, mirrored] {
                            assert!(pixel.red() > 200 && pixel.green() < 110, "{size}: {x},{y}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn scroll_arrows_align_with_the_wheel() {
        let glyph = input_prompts::glyphs::mouse("WHEEL");
        let image = raster(&glyph.svg(), 64, 64).unwrap();
        for y in [8, 27, 45] {
            let pixel = image.pixel(glyph.width / 2, y).unwrap();
            assert!(pixel.red() > 200 && pixel.green() < 130);
        }
    }

    #[test]
    #[allow(unsafe_code)]
    fn validates_dib_bounds_and_arrow_tip() {
        let mut data = [0u8; 64 * 64 * 4];
        // SAFETY: data is an exclusive 64x64 allocation, never overstated.
        unsafe {
            assert!(!band_cursor_bgra(
                64,
                64,
                data.as_mut_ptr(),
                data.len() - 1,
                8
            ));
            assert!(!band_cursor_bgra(
                64,
                64,
                std::ptr::null_mut(),
                data.len(),
                8
            ));
            assert!(!band_cursor_bgra(
                u32::MAX,
                64,
                data.as_mut_ptr(),
                data.len(),
                8
            ));
            assert!(!band_cursor_bgra(64, 64, data.as_mut_ptr(), data.len(), 0));
            assert!(band_cursor_bgra(64, 64, data.as_mut_ptr(), data.len(), 4));
            let faded = data;
            assert!(band_cursor_bgra(64, 64, data.as_mut_ptr(), data.len(), 8));
            for (full, half) in data.iter().zip(faded) {
                assert_eq!(full.div_ceil(2), half);
            }
        }
        let (x, y) = cursor::HOTSPOT;
        assert_eq!(data[((y * 64 + x) * 4 + 3) as usize], 255);
    }
}
