//! Encode physical controls in PS3 receiver order, independently of the
//! decoder. This keeps swapped bits and shifted fields observable in tests.
use crate::guitar::Model;

#[derive(Default)]
pub(super) struct Controls {
    pub frets: [bool; 6],
    pub directions: [bool; 4],
    pub start: bool,
    pub select: bool,
    pub whammy: bool,
    pub solo: bool,
    plucked: [bool; 6],
    velocities: [u8; 6],
}

impl Controls {
    pub fn pick(&mut self, string: usize, down: bool) {
        if down && !self.plucked[string] {
            // A receiver latches velocity until the next strike. Alternate two
            // nonzero values to exercise consecutive picks on the same string.
            let velocity = &mut self.velocities[string];
            *velocity = if *velocity == 96 { 97 } else { 96 };
        }
        self.plucked[string] = down;
    }

    pub fn report(&self, model: Model) -> [u8; 27] {
        let mut bytes = [0; 27];
        bytes[1] = u8::from(self.select) | (u8::from(self.start) << 1);
        let [up, down, left, right] = self.directions;
        let vertical = i8::from(down) - i8::from(up);
        let horizontal = i8::from(right) - i8::from(left);
        bytes[2] = hat(horizontal, if model == Model::Live { 0 } else { vertical });
        bytes[3..5].fill(128);
        let half_axis = if self.whammy { 255 } else { 128 };
        match model {
            Model::RockBand => {
                bytes[0] = self.buttons([1, 2, 3, 0, 4]) | (u8::from(self.solo) << 6);
                bytes[5] = if self.whammy { 255 } else { 0 };
            }
            Model::GuitarHero => {
                bytes[0] = self.buttons([1, 2, 0, 3, 4]);
                bytes[5] = half_axis;
            }
            Model::Live => {
                bytes[0] = self.buttons([1, 2, 3, 0, 4, 5]);
                bytes[4] = match vertical {
                    -1 => 0,
                    1 => 255,
                    _ => 128,
                };
                bytes[6] = half_axis;
            }
            Model::Mustang | Model::Squier => {
                // Hold fret N on string N. Leave string six open.
                for group in 0..2 {
                    let mut word = 0u16;
                    for offset in 0..3 {
                        let string = group * 3 + offset;
                        if self.frets[string] {
                            word |= (string as u16 + 1) << (5 * offset);
                        }
                        bytes[9 + string] =
                            self.velocities[string] | (u8::from(self.frets[string]) << 7);
                    }
                    let start = 5 + group * 2;
                    bytes[start..start + 2].copy_from_slice(&word.to_le_bytes());
                }
            }
        }
        bytes
    }

    fn buttons<const N: usize>(&self, bits: [u8; N]) -> u8 {
        self.frets
            .iter()
            .zip(bits)
            .fold(0, |mask, (&down, bit)| mask | (u8::from(down) << bit))
    }
}

fn hat(x: i8, y: i8) -> u8 {
    match (x, y) {
        (0, -1) => 0,
        (1, -1) => 1,
        (1, 0) => 2,
        (1, 1) => 3,
        (0, 1) => 4,
        (-1, 1) => 5,
        (-1, 0) => 6,
        (-1, -1) => 7,
        _ => 8,
    }
}
