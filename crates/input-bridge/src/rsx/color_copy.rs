//! A display save or restore copies the same rectangle between two bound
//! local color tiles. The GCM adapter supplies the original command fields
//! and the engine supplies the registered display extent.
#[derive(Clone, Copy)]
#[repr(C)]
pub struct ColorCopy {
    source_base: u32,
    destination_base: u32,
    tile_bytes: u32,
    pitch_bytes: u32,
    offset_bytes: u32,
    width: u32,
    height: u32,
    input_size: u32,
    output_size: u32,
    clip_size: u32,
    step_x: u32,
    step_y: u32,
}

const UNIT_STEP: u32 = 1 << 20;
const PIXEL_BYTES: u32 = 4;

/// Both tiles have identical pitch, length and relative byte offset.
/// Admission covers the whole command or leaves it to guest coherence.
#[unsafe(no_mangle)]
pub extern "C" fn band_can_copy_color(copy: ColorCopy) -> bool {
    if copy.step_x != UNIT_STEP
        || copy.step_y != UNIT_STEP
        || copy.input_size != copy.output_size
        || copy.clip_size != copy.output_size
        || copy.source_base.abs_diff(copy.destination_base) < copy.tile_bytes
        || copy
            .source_base
            .max(copy.destination_base)
            .checked_add(copy.tile_bytes)
            .is_none()
        || copy.pitch_bytes == 0
        || !copy.source_base.is_multiple_of(PIXEL_BYTES)
        || !copy.destination_base.is_multiple_of(PIXEL_BYTES)
        || !copy.pitch_bytes.is_multiple_of(PIXEL_BYTES)
        || !copy.offset_bytes.is_multiple_of(PIXEL_BYTES)
        || copy.width > copy.pitch_bytes / PIXEL_BYTES
        || copy.height > copy.tile_bytes / copy.pitch_bytes
    {
        return false;
    }

    let x = (copy.offset_bytes % copy.pitch_bytes) / PIXEL_BYTES;
    let y = copy.offset_bytes / copy.pitch_bytes;
    let columns = copy.output_size & 0xffff;
    let rows = copy.output_size >> 16;
    columns > 0
        && rows > 0
        && columns <= copy.width.saturating_sub(x)
        && rows <= copy.height.saturating_sub(y)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAVE: ColorCopy = ColorCopy {
        source_base: 0x10000,
        destination_base: 0x2220000,
        tile_bytes: 0x880000,
        pitch_bytes: 8192,
        offset_bytes: 0,
        width: 1920,
        height: 1080,
        input_size: 0x04000400,
        output_size: 0x04000400,
        clip_size: 0x04000400,
        step_x: UNIT_STEP,
        step_y: UNIT_STEP,
    };

    #[test]
    fn padded_frame_saves_and_restores_all_four_rectangles() {
        assert_eq!(size_of::<ColorCopy>(), 48);
        for (offset_bytes, size) in [
            (0, 0x4000400),
            (4096, 0x4000380),
            (0x800000, 0x380400),
            (0x801000, 0x380380),
        ] {
            let mut command = ColorCopy {
                offset_bytes,
                input_size: size,
                output_size: size,
                clip_size: size,
                ..SAVE
            };
            assert!(band_can_copy_color(command));
            std::mem::swap(&mut command.source_base, &mut command.destination_base);
            assert!(band_can_copy_color(command));
        }
    }

    #[test]
    fn transformations_aliases_and_partial_rectangles_keep_guest_handling() {
        for command in [
            ColorCopy {
                source_base: 1,
                ..SAVE
            },
            ColorCopy {
                destination_base: SAVE.destination_base + 1,
                ..SAVE
            },
            ColorCopy {
                width: 0,
                height: 0,
                ..SAVE
            },
            ColorCopy {
                step_x: UNIT_STEP / 2,
                ..SAVE
            },
            ColorCopy { step_y: 0, ..SAVE },
            ColorCopy {
                input_size: 0,
                ..SAVE
            },
            ColorCopy {
                clip_size: 0x4000380,
                ..SAVE
            },
            ColorCopy {
                destination_base: SAVE.source_base + 4,
                ..SAVE
            },
            ColorCopy {
                source_base: u32::MAX,
                ..SAVE
            },
            ColorCopy {
                offset_bytes: 2,
                ..SAVE
            },
            ColorCopy {
                offset_bytes: 4096,
                ..SAVE
            },
            ColorCopy {
                offset_bytes: 0x800000,
                ..SAVE
            },
            ColorCopy {
                pitch_bytes: 0,
                ..SAVE
            },
            ColorCopy {
                pitch_bytes: 4096,
                ..SAVE
            },
            ColorCopy {
                tile_bytes: 0x800000,
                ..SAVE
            },
        ] {
            assert!(!band_can_copy_color(command));
        }
    }
}
