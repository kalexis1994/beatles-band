use super::bridge::stage_for_test;
use super::*;

fn surface(width: u32, height: u32) -> Source {
    Source {
        format: 0x85,
        width,
        height,
        mip_count: 1,
        pitch: 0,
        remap: 0xaae4,
    }
}

fn reference_index(mut x: u32, mut y: u32, mut width: u32, mut height: u32) -> usize {
    let mut index = 0;
    let mut bit = 1;
    while width > 1 || height > 1 {
        if width > 1 {
            index |= (x & 1) * bit;
            x >>= 1;
            bit <<= 1;
            width >>= 1;
        }
        if height > 1 {
            index |= (y & 1) * bit;
            y >>= 1;
            bit <<= 1;
            height >>= 1;
        }
    }
    index as usize
}

#[test]
fn swizzled_rectangles_match_bit_interleaving_in_both_directions() {
    for width in [1, 2, 4, 16, 128] {
        for height in [1, 2, 8, 64, 256] {
            let source = surface(width, height);
            let input: Vec<u8> = (0..width * height).flat_map(u32::to_be_bytes).collect();
            let chain = source.plan(input.len(), usize::MAX).unwrap();
            let mut output = vec![[0xcc; 4]; chain.upload_bytes / 4];

            stage_for_test(&source, &input, &mut output);
            let stride = chain.levels[0].row_texels;
            for y in 0..height {
                for x in 0..width {
                    let index = reference_index(x, y, width, height) as u32;
                    let [a, r, g, b] = index.to_be_bytes();
                    let pixel = output[y as usize * stride + x as usize];
                    assert_eq!(pixel, [r, g, b, a]);
                }
            }
        }
    }
}

#[test]
fn pitch_padding_channel_constants_and_packed_formats_match_guest_conversion() {
    for (format, bytes, expected) in [
        (0x81, &[17][..], [17, 17, 17, 255]),
        (0x83, &[0x12, 0x34], [34, 51, 68, 17]),
        (0x84, &[0x7b, 0xef], [123, 125, 123, 255]),
        (0x85, &[1, 2, 3, 4], [2, 3, 4, 1]),
        (0x8b, &[9, 22], [9, 9, 22, 255]),
        (0x90, &[91, 2, 3, 4], [91, 91, 91, 255]),
    ] {
        let mut source = Source {
            format,
            pitch: 8,
            ..surface(1, 2)
        };
        let mut input = [0xcc; 16];
        input[8..8 + bytes.len()].copy_from_slice(bytes);
        for (remap, result) in [(0xaae4, expected), (0x4c0c, [expected[2], 0, 255, 0])] {
            source.remap = remap;

            let mut output = [[0xcc; 4]; 128];
            stage_for_test(&source, &input, &mut output);
            assert_eq!(output[64], result);
            assert_eq!(output[65], [0xcc; 4]);
        }
    }
}

#[test]
fn placement_matches_d3d_for_small_mips_and_rejects_bad_inputs() {
    let mut source = Source {
        mip_count: 5,
        ..surface(8, 1)
    };
    let chain = source.plan(60, 1792).unwrap();
    assert_eq!(chain.count, 4);
    assert_eq!(chain.levels[3].extent.offset_bytes, 1536);
    assert!(source.plan(60, 1791).is_none());
    assert!(source.plan(61, 1792).is_none());
    source.pitch = 32;
    assert!(source.plan(32, 1792).is_none());
    source.mip_count = 1;
    source.pitch = 31;
    assert!(source.plan(31, 1792).is_none());
    assert!(surface(3, 2).plan(24, 512).is_none());
    assert!(surface(0, 2).plan(0, 512).is_none());
    assert!(surface(8192, 1).plan(32768, 32768).is_none());
    assert!(
        Source {
            format: 0x86,
            ..surface(4, 4)
        }
        .plan(8, 1024)
        .is_none()
    );
}
