//! Validate a linear BC face before the adapter reserves coherent Vulkan storage.
//! The engine lends a contiguous span and retains ownership of the guest mapping.
const MAX_LEVELS: usize = 14;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct BlockUpload {
    bytes: u32,
    offsets: [u32; MAX_LEVELS],
}

/// Return zero bytes for the ordinary per-level path. Mips smaller than a
/// compression block still occupy one full block, aligned to its byte size.
#[unsafe(no_mangle)]
pub extern "C" fn band_vulkan_block_upload(
    mut width: u32,
    mut height: u32,
    block_bytes: u32,
    levels: u32,
    span: u32,
) -> BlockUpload {
    let fallback = BlockUpload::default();
    if width == 0
        || height == 0
        || !matches!(block_bytes, 8 | 16)
        || !(1..=MAX_LEVELS as u32).contains(&levels)
        || levels > width.max(height).ilog2() + 1
    {
        return fallback;
    }
    let mut upload = BlockUpload::default();
    for offset in &mut upload.offsets[..levels as usize] {
        *offset = upload.bytes;
        let Some(end) = width
            .div_ceil(4)
            .checked_mul(height.div_ceil(4))
            .and_then(|blocks| blocks.checked_mul(block_bytes))
            .and_then(|size| size.checked_add(upload.bytes))
        else {
            return fallback;
        };
        upload.bytes = end;
        width = (width / 2).max(1);
        height = (height / 2).max(1);
    }
    if upload.bytes == span {
        upload
    } else {
        fallback
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packed_mips_include_partial_blocks_and_one_pixel_tails() {
        assert_eq!(size_of::<BlockUpload>(), 60);
        for block in [8, 16] {
            let upload = band_vulkan_block_upload(9, 5, block, 4, 9 * block);
            assert_eq!(upload.bytes, 9 * block);
            assert_eq!(upload.offsets[..4], [0, 6 * block, 7 * block, 8 * block]);
            assert_eq!(
                band_vulkan_block_upload(1, 8, block, 2, 3 * block).bytes,
                3 * block
            );
        }
    }

    #[test]
    fn rejects_incompatible_spans_formats_and_overflow() {
        for (width, height, block, levels, bytes) in [
            (0, 4, 8, 1, 8),
            (4, 4, 4, 1, 4),
            (4, 4, 8, 0, 0),
            (4, 4, 8, 4, 32),
            (4, 4, 8, 1, 7),
            (4, 4, 8, 1, 9),
            (16384, 1, 8, 15, 65536),
            (u32::MAX, u32::MAX, 16, 1, 16),
            (65536, 65536, 16, 2, 1 << 30),
        ] {
            assert_eq!(
                band_vulkan_block_upload(width, height, block, levels, bytes).bytes,
                0
            );
        }
    }
}
