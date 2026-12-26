use super::*;

fn silent_frame(header: [u8; 4], len: usize) -> Vec<u8> {
    let mut bytes = vec![0; len];
    bytes[..4].copy_from_slice(&header);
    bytes
}

#[test]
fn parses_one_frame_in_a_window_with_crc_and_padding() {
    for (format, len) in [(0x90, 261), (0x92, 262)] {
        let input = silent_frame([0xff, 0xf2, format, 0xc0], 1024);
        assert_eq!(
            Frame::parse(&input),
            Some(Frame {
                len,
                samples: 576,
                channels: 1,
                rate: 22050
            })
        );
        assert_eq!(Frame::parse(&input[..len - 1]), None);
    }
}

#[test]
fn rejects_reserved_headers_and_missing_sync() {
    for header in [
        [0, 0xfb, 0x90, 0],
        [0xff, 0xeb, 0x90, 0],
        [0xff, 0xfd, 0x90, 0],
        [0xff, 0xfb, 0x9c, 0],
        [0xff, 0xfb, 0xf0, 0],
        [0xff, 0xfb, 0, 0],
    ] {
        assert_eq!(Frame::parse(&silent_frame(header, 2048)), None);
    }
    assert_eq!(Frame::parse(&[0xff; 3]), None);
}

#[test]
fn decodes_interleaved_streams_and_resets_reused_destinations() {
    let mono = silent_frame([0xff, 0xf3, 0x92, 0xc0], 262);
    let stereo = silent_frame([0xff, 0xfb, 0x90, 0], 417);
    let mut planes = [0xab; CHANNEL_STRIDE * CHANNELS];
    for reset in [true, false] {
        assert_eq!(decode(1, reset, &mono, &mut planes), (262 << 16) | 1152);
        assert!(planes.iter().all(|&b| b == 0));
        planes.fill(0xab);
        assert_eq!(decode(2, reset, &stereo, &mut planes), (417 << 16) | 2304);
        assert!(planes.iter().all(|&b| b == 0));
    }
    assert_eq!(decode(2, true, &mono, &mut planes), (262 << 16) | 1152);
}

#[test]
fn invalid_input_leaves_output_untouched() {
    let mut planes = [0xab; CHANNEL_STRIDE * CHANNELS];
    assert_eq!(decode(1, false, &[0; 128], &mut planes), 0);
    assert!(planes.iter().all(|&b| b == 0xab));
}
