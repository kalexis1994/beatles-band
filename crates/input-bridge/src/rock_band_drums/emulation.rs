//! Synthetic USB snapshots. Keyboard taps and automated trials both enter
//! the receiver as complete packets, including an explicit neutral release.
use super::{Model, report::*};
use crate::drum_surface::DrumSurface;

#[derive(Clone, Copy, Default)]
pub(super) struct Contacts {
    pub pads: [Option<u8>; 4],
    pub cymbals: [Option<u8>; 3],
    pub pedals: u8,
}

impl Contacts {
    pub fn hit(&mut self, surface: DrumSurface, velocity: u8) {
        use DrumSurface::*;
        match surface {
            RedPad => self.pads[0] = Some(velocity),
            YellowTom => self.pads[1] = Some(velocity),
            BlueTom => self.pads[2] = Some(velocity),
            GreenTom => self.pads[3] = Some(velocity),
            Kick => self.pedals |= 1,
            YellowCymbal => self.cymbals[0] = Some(velocity),
            BlueCymbal => self.cymbals[1] = Some(velocity),
            GreenCymbal => self.cymbals[2] = Some(velocity),
        }
    }

    pub fn packet(mut self, model: Model) -> [u8; 27] {
        let mut packet = [0; 27];
        packet[2] = NEUTRAL;
        packet[3..7].fill(128);
        for axis in packet[19..].chunks_exact_mut(2) {
            axis.copy_from_slice(&512u16.to_le_bytes());
        }
        if model != Model::Pro {
            for (pad, cymbal) in self.pads[1..].iter_mut().zip(self.cymbals) {
                *pad = pad.or(cymbal);
            }
            self.cymbals = [None; 3];
        }
        packet[0] = (self.pedals & if model == Model::Rb1 { 1 } else { 3 }) << 4;
        for (lane, value) in self.pads.into_iter().enumerate() {
            if let Some(velocity) = value {
                packet[0] |= COLORS[lane];
                if model != Model::Rb1 {
                    packet[1] |= PAD;
                    packet[PRESSURE[lane]] = !velocity;
                }
            }
        }
        for (lane, value) in self.cymbals.into_iter().enumerate() {
            if let Some(velocity) = value {
                packet[0] |= COLORS[lane + 1];
                packet[1] |= CYMBAL;
                let shared = self.pads[lane + 1].is_some();
                packet[if shared {
                    PRESSURE[0]
                } else {
                    PRESSURE[lane + 1]
                }] = !velocity;
            }
        }
        packet[2] = match self.cymbals {
            [Some(_), None, _] => 0,
            [None, Some(_), _] => 4,
            _ => NEUTRAL,
        };
        packet
    }
}
