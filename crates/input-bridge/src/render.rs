use input_prompts::{controls::Device, cursor, guide};
use resvg::{tiny_skia, usvg};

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

/// Render the pointer (0) or one of the three device legends into a Windows DIB.
///
/// # Safety
/// Caller exclusively owns the output DIB with at least capacity writable bytes.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn band_render_bgra(
    kind: u8,
    width: u32,
    height: u32,
    output: *mut u8,
    capacity: usize,
) -> bool {
    if output.is_null() || !(1..=4096).contains(&width) || !(1..=512).contains(&height) {
        return false;
    }
    let size = (width * height * 4) as usize;
    if size > capacity {
        return false;
    }
    let source = match kind {
        0 => cursor::POINTER.to_owned(),
        1 => guide::legend(Device::Keyboard),
        2 => guide::legend(Device::Mouse),
        3 => guide::legend(Device::Xbox),
        _ => return false,
    };
    let Some(image) = raster(&source, width, height) else {
        return false;
    };
    // SAFETY: the caller provides exclusive DIB storage, validated length above.
    let bytes = unsafe { std::slice::from_raw_parts_mut(output, size) };
    bytes.copy_from_slice(image.data());
    for p in bytes.chunks_exact_mut(4) {
        p.swap(0, 2);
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
    #[allow(unsafe_code)]
    fn validates_dib_bounds_and_arrow_tip() {
        let mut data = [0u8; 64 * 64 * 4];
        // SAFETY: data is an exclusive 64x64 allocation, never overstated.
        unsafe {
            assert!(!band_render_bgra(
                0,
                64,
                64,
                data.as_mut_ptr(),
                data.len() - 1
            ));
            assert!(!band_render_bgra(
                0,
                64,
                64,
                std::ptr::null_mut(),
                data.len()
            ));
            assert!(!band_render_bgra(
                0,
                u32::MAX,
                64,
                data.as_mut_ptr(),
                data.len()
            ));
            assert!(band_render_bgra(0, 64, 64, data.as_mut_ptr(), data.len()));
        }
        let (x, y) = cursor::HOTSPOT;
        assert_eq!(data[((y * 64 + x) * 4 + 3) as usize], 255);
    }
}
