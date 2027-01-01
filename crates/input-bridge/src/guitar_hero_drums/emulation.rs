//! Generate the controller's input bytes without consulting drum targets.
use super::{Contact, Model};

pub(super) enum Packet {
    Ps3([u8; 27]),
    Xusb([u8; 18]),
}

impl Packet {
    pub fn bytes(&self) -> &[u8] {
        match self {
            Self::Ps3(report) => report,
            Self::Xusb(report) => report,
        }
    }

    pub fn encode(model: Model, hits: impl Iterator<Item = (Contact, u8)>) -> Self {
        let mut packet = match model {
            Model::WorldTour | Model::WarriorsOfRock => {
                // PS3 revisions 0108 and 0005 share their input layout.
                let mut bytes = [0; 27];
                bytes[2] = 8;
                bytes[3..5].fill(128);
                bytes[6] = 128;
                Self::Ps3(bytes)
            }
            Model::Xbox360 => {
                // XInput gamepad body with the six optional XUSB MIDI bytes.
                let mut bytes = [0; 18];
                bytes[0] = 0x40;
                Self::Xusb(bytes)
            }
        };
        for (hit, velocity) in hits {
            let velocity = velocity.min(127);
            match &mut packet {
                Self::Ps3(bytes) => {
                    let (bit, offset) = match hit {
                        Contact::Snare => (4, 12),
                        Contact::YellowCymbal => (8, 11),
                        Contact::BlueTom => (1, 14),
                        Contact::OrangeCymbal => (32, 16),
                        Contact::GreenTom => (2, 13),
                        Contact::Kick | Contact::HiHatPedal => (16, 15),
                    };
                    bytes[0] |= bit;
                    bytes[offset] = velocity;
                    if hit == Contact::HiHatPedal {
                        bytes[5] = 0x99;
                        bytes[19] = 100;
                        bytes[23] = velocity;
                    }
                }
                Self::Xusb(bytes) => {
                    let (bit, offset) = match hit {
                        Contact::Snare => (32, 7),
                        Contact::YellowCymbal => (128, 8),
                        Contact::BlueTom => (64, 9),
                        Contact::OrangeCymbal => (2, 10),
                        Contact::GreenTom => (16, 6),
                        Contact::Kick | Contact::HiHatPedal => (1, 11),
                    };
                    bytes[1] |= bit;
                    bytes[offset] = velocity;
                    if hit == Contact::HiHatPedal {
                        bytes[12..15].copy_from_slice(&[0x99, 100, velocity]);
                    }
                }
            }
        }
        packet
    }
}
