//! Shared four-lane contacts and the PS3 and Wii HID decoder. See the PlasticBand protocol
//! references in docs/instrument-roadmap.md. Offsets exclude the Windows ID.
use super::Model;
use input_prompts::controls::Button;

pub(super) const RED: u8 = 4;
pub(super) const YELLOW: u8 = 8;
pub(super) const BLUE: u8 = 1;
pub(super) const GREEN: u8 = 2;
pub(crate) const COLORS: [u8; 4] = [RED, YELLOW, BLUE, GREEN];
pub(super) const PRESSURE: [usize; 4] = [12, 11, 14, 13];
pub(crate) const PAD: u8 = 4;
pub(crate) const CYMBAL: u8 = 8;
pub(super) const NEUTRAL: u8 = 8;

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Frame {
    pub pads: u8,
    pub cymbals: u8,
    pub pedals: u8,
    pub navigation: u16,
    pub pad_velocity: [Option<u8>; 4],
    pub cymbal_velocity: [Option<u8>; 3],
}

impl Model {
    pub(crate) fn decode(self, bytes: &[u8]) -> Option<Frame> {
        let payload: &[u8; 27] = match bytes {
            [0, body @ ..] if body.len() == 27 => body,
            body if body.len() == 27 => body,
            _ => return None,
        }
        .try_into()
        .ok()?;
        let colors = payload[0] & 15;
        let flags = payload[1];
        let hat = payload[2];
        let mut navigation = direction(hat)?;
        if flags & 1 != 0 {
            navigation |= Button::Select as u16;
        }
        if flags & 2 != 0 {
            navigation |= Button::Start as u16;
        }
        Some(self.contacts(Contacts {
            colors,
            pad: flags & PAD != 0,
            cymbal: flags & CYMBAL != 0,
            pedals: (payload[0] >> 4) & 3,
            navigation,
            velocities: PRESSURE.map(|offset| !payload[offset]),
        }))
    }
}

/// Wire formats disagree on bit positions and velocity polarity, but share
/// the rules for assigning simultaneous colors and borrowing the D-pad.
pub(crate) struct Contacts {
    pub colors: u8,
    pub pad: bool,
    pub cymbal: bool,
    pub pedals: u8,
    pub navigation: u16,
    pub velocities: [u8; 4],
}

impl Model {
    pub(crate) fn contacts(self, input: Contacts) -> Frame {
        let Contacts {
            colors,
            pad,
            cymbal,
            pedals,
            mut navigation,
            velocities,
        } = input;
        let mut frame = Frame {
            pedals: pedals & if self == Self::Rb1 { 1 } else { 3 },
            ..Frame::default()
        };
        if self == Self::Rb1 {
            frame.pads = colors;
        } else {
            if cymbal {
                frame.cymbals = if !pad {
                    colors & !RED
                } else if navigation & Button::Up as u16 != 0 {
                    YELLOW
                } else if navigation & Button::Down as u16 != 0 {
                    BLUE
                } else {
                    GREEN
                };
                navigation &= Button::Start as u16 | Button::Select as u16;
            }
            if pad {
                // One color with both flags represents two physical contacts.
                frame.pads = if colors == frame.cymbals {
                    colors
                } else {
                    colors & !frame.cymbals
                };
            }
            // Without either flag the colors are face buttons or a release
            // tail. Do not turn them into additional hits.
            for (lane, color) in COLORS.into_iter().enumerate() {
                if frame.pads & color != 0 {
                    frame.pad_velocity[lane] = Some(velocities[lane]);
                }
                if lane != 0 && frame.cymbals & color != 0 {
                    let shared = frame.pads & color != 0;
                    frame.cymbal_velocity[lane - 1] =
                        Some(velocities[if shared { 0 } else { lane }]);
                }
            }
        }
        frame.navigation = navigation;
        frame
    }
}

pub(crate) fn direction(hat: u8) -> Option<u16> {
    use Button::{Down, Left, Right, Up};
    let (up, right, down, left) = (Up as u16, Right as u16, Down as u16, Left as u16);
    Some(match hat {
        0 => up,
        1 => up | right,
        2 => right,
        3 => right | down,
        4 => down,
        5 => down | left,
        6 => left,
        7 => left | up,
        NEUTRAL => 0,
        _ => return None,
    })
}
