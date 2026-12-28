//! Harmonix PS3 cover textures store a 32-byte header followed by BC1 mip levels.
//! Keep only the largest level compressed until the UI needs its pixels.
use std::sync::Arc;

#[derive(Clone, PartialEq, Eq)]
pub struct Cover {
    side: u16,
    blocks: Arc<[u8]>,
}

impl std::fmt::Debug for Cover {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Cover").field("side", &self.side).finish()
    }
}

impl Cover {
    pub(super) fn read(bytes: &[u8]) -> Option<Self> {
        let header = bytes.get(..32)?;
        let side = u16::from_le_bytes([header[7], header[8]]);
        if !header.starts_with(&[1, 4, 8, 0, 0, 0])
            || header[7..9] != header[9..11]
            || !side.is_power_of_two()
            || !(4..=512).contains(&side)
        {
            return None;
        }
        let len = usize::from(side).pow(2) / 2;
        Some(Self {
            side,
            blocks: bytes.get(32..32 + len)?.into(),
        })
    }

    pub fn side(&self) -> u32 {
        self.side.into()
    }

    /// Premultiplied RGBA8. BC1 transparency is binary.
    pub fn pixels(&self) -> Vec<u8> {
        let width = usize::from(self.side);
        let mut rgba = vec![0; width * width * 4];
        let stride = width / 4;
        for (i, &[a, b, c, d, e, f, g, h]) in self.blocks.as_chunks::<8>().0.iter().enumerate() {
            let colors = palette(u16::from_le_bytes([a, b]), u16::from_le_bytes([c, d]));
            let mut indices = u32::from_le_bytes([e, f, g, h]);
            for pixel in 0..16 {
                let row = i / stride * 4 + pixel / 4;
                let col = i % stride * 4 + pixel % 4;
                let offset = (row * width + col) * 4;
                rgba[offset..offset + 4].copy_from_slice(&colors[(indices & 3) as usize]);
                indices >>= 2;
            }
        }
        rgba
    }
}

fn palette(a: u16, b: u16) -> [[u8; 4]; 4] {
    let rgb = |v: u16| {
        [
            ((v >> 11) * 255 / 31) as u8,
            (((v >> 5) & 63) * 255 / 63) as u8,
            ((v & 31) * 255 / 31) as u8,
            255,
        ]
    };
    let (first, second) = (rgb(a), rgb(b));
    let mix = |x: u16, y: u16| {
        std::array::from_fn(|i| {
            ((u16::from(first[i]) * x + u16::from(second[i]) * y) / (x + y)) as u8
        })
    };
    if a > b {
        [first, second, mix(2, 1), mix(1, 2)]
    } else {
        [first, second, mix(1, 1), [0; 4]]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_truncation_and_decodes_bc1_in_row_order() {
        let mut bytes = vec![0; 32];
        bytes[..11].copy_from_slice(&[1, 4, 8, 0, 0, 0, 0, 4, 0, 4, 0]);
        assert!(Cover::read(&bytes).is_none());
        bytes.extend([0, 248, 31, 0, 0xe4, 0, 0, 0]);
        let Some(cover) = Cover::read(&bytes) else {
            panic!("valid square")
        };
        assert_eq!(
            &cover.pixels()[..16],
            &[
                255, 0, 0, 255, 0, 0, 255, 255, 170, 0, 85, 255, 85, 0, 170, 255
            ]
        );
        assert_eq!(palette(0, 1)[3], [0; 4]);
        bytes[9] = 8;
        assert!(Cover::read(&bytes).is_none());
    }
}
