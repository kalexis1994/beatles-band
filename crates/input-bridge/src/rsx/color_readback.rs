//! The transfer engine splits a surface copy into rectangles. Read a large
//! producer once, but keep small, isolated reads proportional to their size.

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ColorRead {
    serial: u64,
    cached_serial: u64,
    surface: u32,
    cached_surface: u32,
    width: u32,
    height: u32,
    x: u32,
    y: u32,
    columns: u32,
    rows: u32,
}

#[derive(Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum ReadPlan {
    Rectangle,
    Capture,
    Reuse,
}

/// Serials identify completed writes within one renderer lifetime. The
/// backend also invalidates the capture on guest uploads and destruction.
#[unsafe(no_mangle)]
pub extern "C" fn band_color_read_plan(read: ColorRead) -> ReadPlan {
    if read.serial == 0
        || read.surface == 0
        || read.columns == 0
        || read.rows == 0
        || read.columns > read.width.saturating_sub(read.x)
        || read.rows > read.height.saturating_sub(read.y)
    {
        return ReadPlan::Rectangle;
    }
    if read.serial == read.cached_serial && read.surface == read.cached_surface {
        return ReadPlan::Reuse;
    }
    let pixels = u64::from(read.width) * u64::from(read.height);
    let requested = u64::from(read.columns) * u64::from(read.rows);
    // Limit speculative RGBA8 staging to 32 MiB and at most four times
    // the requested area. Whole-surface reads already take one transfer.
    if pixels <= 8 * 1024 * 1024 && requested < pixels && requested >= pixels.div_ceil(4) {
        ReadPlan::Capture
    } else {
        ReadPlan::Rectangle
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const FIRST: ColorRead = ColorRead {
        serial: 47,
        cached_serial: 0,
        surface: 2,
        cached_surface: 0,
        width: 1920,
        height: 1080,
        x: 0,
        y: 0,
        columns: 1024,
        rows: 1024,
    };

    #[test]
    fn split_transfer_reads_one_version_once_including_short_edge_tiles() {
        assert_eq!(size_of::<ColorRead>(), 48);
        assert_eq!(band_color_read_plan(FIRST), ReadPlan::Capture);
        let cached = ColorRead {
            cached_serial: FIRST.serial,
            cached_surface: FIRST.surface,
            ..FIRST
        };
        for (x, y, columns, rows) in [
            (1024, 0, 896, 1024),
            (0, 1024, 1024, 56),
            (1024, 1024, 896, 56),
        ] {
            assert_eq!(
                band_color_read_plan(ColorRead {
                    x,
                    y,
                    columns,
                    rows,
                    ..cached
                }),
                ReadPlan::Reuse
            );
        }
        assert_eq!(
            band_color_read_plan(ColorRead {
                serial: 48,
                ..cached
            }),
            ReadPlan::Capture
        );
        assert_eq!(
            band_color_read_plan(ColorRead {
                surface: 4,
                ..cached
            }),
            ReadPlan::Capture
        );
    }

    #[test]
    fn unknown_writes_small_reads_and_oversized_surfaces_use_the_direct_path() {
        for read in [
            ColorRead { serial: 0, ..FIRST },
            ColorRead {
                columns: 1,
                ..FIRST
            },
            ColorRead { rows: 0, ..FIRST },
            ColorRead {
                x: u32::MAX,
                ..FIRST
            },
            ColorRead { y: 80, ..FIRST },
            ColorRead {
                columns: FIRST.width,
                rows: FIRST.height,
                ..FIRST
            },
            ColorRead {
                width: 4096,
                height: 4096,
                columns: 2048,
                rows: 2048,
                ..FIRST
            },
        ] {
            assert_eq!(band_color_read_plan(read), ReadPlan::Rectangle);
        }
    }
}
