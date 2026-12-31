//! Extra controls on licensed five-fret receivers. The guest uses a Rock Band
//! guitar profile even when the physical receiver speaks Guitar Hero.
use super::{Model, color_buttons};
use crate::instrument::GuitarAction;
use input_prompts::controls::Button;

pub(crate) const PICKUPS: [u8; 5] = [0x19, 0x4c, 0x96, 0xb2, 0xe5];

// PS3 GH5 slider codes indexed by a five-bit chord, green in bit zero.
// The World Tour strip instead reports ranges for adjacent pairs and singles.
pub(crate) const GH5_SLIDER: [u8; 32] = [
    0x80, 0x15, 0x4d, 0x30, 0x9a, 0x99, 0x66, 0x65, 0xc9, 0xc7, 0xc8, 0xc6, 0xaf, 0xad, 0xae, 0xac,
    0xff, 0xfb, 0xfd, 0xf9, 0xfe, 0xfa, 0xfc, 0xf8, 0xe6, 0xe2, 0xe4, 0xe0, 0xe5, 0xe1, 0xe3, 0xdf,
];

fn world_tour_mask(value: u8) -> usize {
    match value {
        0..=0x2f => 1,
        0x30..=0x3f => 3,
        0x40..=0x5f => 2,
        0x60..=0x6f => 6,
        0x70..=0x8f => 0,
        0x90..=0x9f => 4,
        0xa0..=0xaf => 12,
        0xb0..=0xcf => 8,
        0xd0..=0xef => 24,
        0xf0..=0xff => 16,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Performance {
    pub buttons: u16,
    pub pickup: Option<u8>,
}

#[derive(Default)]
pub(super) struct ReceiverState {
    pickup: Option<u8>,
    tilted: bool,
    slider_ready: bool,
}

impl ReceiverState {
    pub fn read(
        &mut self,
        model: Model,
        bytes: &[u8; 27],
        whammy: &mut u8,
        previous_whammy: u8,
    ) -> Performance {
        let r1 = bytes[0] & 0x20 != 0;
        match model {
            Model::RockBand => {
                // Idle reports recenter both axes. Keep the last notch and
                // avoid creating a half bend after a released bar.
                if bytes[6] != 0x7f {
                    self.pickup = Some(PICKUPS[usize::from(bytes[6] / 51).min(4)]);
                }
                if *whammy == 0x7f && previous_whammy == 0 {
                    *whammy = 0;
                }
                Performance {
                    buttons: if r1 { Button::RightBumper as u16 } else { 0 },
                    pickup: self.pickup,
                }
            }
            Model::GuitarHero | Model::GuitarHero5 | Model::WorldTour => {
                let mut buttons = self.slider(model, bytes[6]);
                if r1 {
                    buttons |= GuitarAction::Beatlemania.button() as u16;
                }
                // Pointing up decreases X. A dead band around the threshold
                // prevents multiple activations as the neck settles.
                let x = u16::from_le_bytes([bytes[19], bytes[20]]);
                self.tilted = match x {
                    384..=430 => true,
                    431..=469 => self.tilted,
                    _ => false,
                };
                if self.tilted {
                    buttons |= Button::RightBumper as u16;
                }
                Performance {
                    buttons,
                    pickup: None,
                }
            }
            Model::Live | Model::Mustang | Model::Squier => Performance::default(),
        }
    }

    fn slider(&mut self, model: Model, raw: u8) -> u16 {
        let mask = match model {
            Model::WorldTour => world_tour_mask(raw),
            Model::GuitarHero5 => {
                let Some(mask) = GH5_SLIDER.iter().position(|&value| value == raw) else {
                    return 0;
                };
                mask
            }
            _ => return 0,
        };
        // An uninitialized strip can report an endpoint on connection.
        self.slider_ready |= mask == 0;
        if !self.slider_ready {
            return 0;
        }
        color_buttons(std::array::from_fn(|i| mask & (1 << i) != 0))
    }
}
