//! PS3-style USB instrument layouts documented by TheNathannator/PlasticBand.
//! Offsets exclude the optional zero report ID exposed by Windows.
use input_prompts::controls::Button;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Model {
    RockBand,
    GuitarHero,
    GuitarHero5,
    WorldTour,
    Live,
    Mustang,
    Squier,
}

pub(super) enum Neck {
    Standard([bool; 5]),
    Live {
        black: [bool; 3],
        white: [bool; 3],
    },
    Pro {
        colors: [bool; 5],
        velocities: [u8; 6],
        frets: [u8; 6],
    },
}

pub(super) struct Position {
    pub neck: Neck,
    pub navigation: u16,
    pub whammy: u8,
}

impl Model {
    pub fn identify(vendor: u16, product: u16, revision: u16) -> Option<Self> {
        Some(match (vendor, product) {
            (0x12ba, 0x0200) | (0x1bad, 0x0004 | 0x3010) => Self::RockBand,
            // Les Paul, PS3 World Tour and Warriors of Rock share revision
            // 0x0108. Do not guess a touch protocol for those receivers.
            (0x12ba, 0x0100) if revision == 5 => Self::GuitarHero5,
            (0x12ba, 0x0100) => Self::GuitarHero,
            (0x1430, 0x474c) => Self::WorldTour,
            (0x12ba, 0x074b) => Self::Live,
            (0x12ba, 0x2430) | (0x1bad, 0x3430) => Self::Mustang,
            (0x12ba, 0x2538) => Self::Squier,
            _ => return None,
        })
    }

    pub(super) fn decode(self, report: &[u8]) -> Option<(Position, &[u8; 27])> {
        let bytes: &[u8; 27] = match report {
            [0, payload @ ..] if payload.len() == 27 => payload,
            payload if payload.len() == 27 => payload,
            _ => return None,
        }
        .try_into()
        .ok()?;
        let pressed = |mask: u8| bytes[0] & mask != 0;
        let mut navigation = hat(bytes[2], self)?;
        if bytes[1] & 1 != 0 {
            navigation |= Button::Select as u16;
        }
        if bytes[1] & 2 != 0 {
            navigation |= Button::Start as u16;
        }
        let (neck, whammy) = match self {
            Self::RockBand => {
                if pressed(64) {
                    navigation |= Button::LeftTrigger as u16;
                }
                (Neck::Standard([2, 4, 8, 1, 16].map(pressed)), bytes[5])
            }
            Self::GuitarHero | Self::GuitarHero5 | Self::WorldTour => (
                Neck::Standard([2, 4, 1, 8, 16].map(pressed)),
                half_axis(bytes[5]),
            ),
            Self::Live => {
                navigation |= match bytes[4] {
                    0 => Button::Up as u16,
                    255 => Button::Down as u16,
                    127 | 128 => 0,
                    _ => return None,
                };
                (
                    Neck::Live {
                        black: [2, 4, 8].map(pressed),
                        white: [1, 16, 32].map(pressed),
                    },
                    half_axis(bytes[6]),
                )
            }
            Self::Mustang | Self::Squier => {
                let words = [5, 7].map(|i| u16::from_le_bytes([bytes[i], bytes[i + 1]]));
                let frets = std::array::from_fn(|i| ((words[i / 3] >> (5 * (i % 3))) & 31) as u8);
                let limit = if self == Self::Mustang { 17 } else { 22 };
                if frets.iter().any(|&f| f > limit) {
                    return None;
                }
                let colors = std::array::from_fn(|i| bytes[9 + i] & 128 != 0);
                let velocities = std::array::from_fn(|i| bytes[9 + i] & 127);
                if bytes[8] & 128 != 0 {
                    navigation |= Button::LeftTrigger as u16;
                }
                for (mask, button) in [
                    (1, Button::Square),
                    (2, Button::Cross),
                    (4, Button::Circle),
                    (8, Button::Triangle),
                ] {
                    if pressed(mask) {
                        navigation |= button as u16;
                    }
                }
                (
                    Neck::Pro {
                        colors,
                        velocities,
                        frets,
                    },
                    0,
                )
            }
        };
        Some((
            Position {
                neck,
                navigation,
                whammy,
            },
            bytes,
        ))
    }
}

fn half_axis(raw: u8) -> u8 {
    (u16::from(raw.saturating_sub(128)) * 255 / 127) as u8
}

fn hat(value: u8, model: Model) -> Option<u16> {
    use Button::{Down, Left, Right, Up};
    Some(match value {
        0 => Up as u16,
        1 => Up as u16 | Right as u16,
        2 => Right as u16,
        3 => Down as u16 | Right as u16,
        4 => Down as u16,
        5 => Down as u16 | Left as u16,
        6 => Left as u16,
        7 => Up as u16 | Left as u16,
        8 => 0,
        15 if model == Model::Live => 0,
        31 if matches!(
            model,
            Model::GuitarHero | Model::GuitarHero5 | Model::WorldTour
        ) =>
        {
            0
        }
        _ => return None,
    })
}
