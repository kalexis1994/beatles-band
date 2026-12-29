//! RSX channel selectors index A,R,G,B. The upload format is R,G,B,A.
use super::{Level, Source, Texel};

#[derive(Clone, Copy)]
pub(super) enum Format {
    Blue,
    Argb4444,
    Rgb565,
    Argb8888,
    GreenBlue,
    Depth24,
}

impl Format {
    pub(super) fn parse(format: u32) -> Option<Self> {
        Some(match format {
            0x81 => Self::Blue,
            0x83 => Self::Argb4444,
            0x84 => Self::Rgb565,
            0x85 => Self::Argb8888,
            0x8b => Self::GreenBlue,
            0x90 => Self::Depth24,
            _ => return None,
        })
    }

    pub(super) fn bytes(self) -> usize {
        match self {
            Self::Blue => 1,
            Self::Argb4444 | Self::Rgb565 | Self::GreenBlue => 2,
            Self::Argb8888 | Self::Depth24 => 4,
        }
    }

    pub(super) fn decode(self, source: &Source, level: &Level, bytes: &[u8], output: &mut [Texel]) {
        let selectors = [1, 2, 3, 0].map(|channel| {
            let shift = channel * 2;
            match (source.remap >> (8 + shift)) & 3u32 {
                0 => 4,
                1 => 5,
                _ => ((source.remap >> shift) & 3u32) as usize,
            }
        });
        let remap = |[a, r, g, b]: [u8; 4]| {
            let values = [a, r, g, b, 0, 255];
            selectors.map(|i| values[i])
        };
        let pitch = source.pitch as usize;
        match self {
            Self::Argb8888 if selectors == [1, 2, 3, 0] => {
                write_rows(level, pitch, bytes, output, |[a, r, g, b]| [r, g, b, a])
            }
            Self::Argb8888 => write_rows(level, pitch, bytes, output, remap),
            Self::Blue => write_rows(level, pitch, bytes, output, |[v]| remap([255, v, v, v])),
            Self::Depth24 => write_rows(level, pitch, bytes, output, |[v, _, _, _]| {
                remap([255, v, v, v])
            }),
            Self::GreenBlue => {
                write_rows(level, pitch, bytes, output, |[g, b]| remap([255, g, g, b]))
            }
            Self::Argb4444 => write_rows(level, pitch, bytes, output, |[ar, gb]| {
                remap([ar >> 4, ar & 15, gb >> 4, gb & 15].map(|v| v * 17))
            }),
            Self::Rgb565 => write_rows(level, pitch, bytes, output, |pixel| {
                let v = u16::from_be_bytes(pixel);
                remap([
                    255,
                    ((v >> 11) * 255 / 31) as u8,
                    (((v >> 5) & 63) * 255 / 63) as u8,
                    ((v & 31) * 255 / 31) as u8,
                ])
            }),
        }
    }
}

fn write_rows<const N: usize>(
    level: &Level,
    pitch: usize,
    bytes: &[u8],
    output: &mut [Texel],
    convert: impl Fn([u8; N]) -> [u8; 4],
) {
    let width = level.extent.width as usize;
    let rows = output.chunks_exact_mut(level.row_texels);
    if pitch != 0 {
        for (row, input) in rows.zip(bytes.chunks_exact(pitch)) {
            for (pixel, &value) in row[..width].iter_mut().zip(input.as_chunks::<N>().0) {
                pixel.write(convert(value));
            }
        }
        return;
    }

    // Morton interleaves the low bits of each axis, then appends the
    // remaining bits of the longer axis. A masked increment walks just
    // one axis without rebuilding the interleave for every texel.
    let height = level.extent.height as usize;
    let smaller = width.min(height);
    let interleaved = smaller * smaller - 1;
    let tail = (width * height - 1) ^ interleaved;
    let x_mask = (interleaved & 0x55555555) | if width > height { tail } else { 0 };
    let y_mask = (width * height - 1) ^ x_mask;
    let pixels = bytes.as_chunks::<N>().0;
    let mut y = 0usize;
    for row in rows {
        let mut x = 0usize;
        for pixel in &mut row[..width] {
            pixel.write(convert(pixels[x | y]));
            x = x.wrapping_sub(x_mask) & x_mask;
        }
        y = y.wrapping_sub(y_mask) & y_mask;
    }
}
