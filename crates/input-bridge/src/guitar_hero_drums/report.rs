//! Decode the five-lane PS3 HID and Xbox 360 XInput layouts documented
//! by PlasticBand. No color inference from the active song happens here.
use super::{Contact, Model};

#[derive(Default, Debug, PartialEq, Eq)]
pub(crate) struct Frame {
    // Zero denotes no impact. A face button without a velocity is not a hit.
    pub velocities: [u8; 7],
}

impl Model {
    pub fn decode(self, bytes: &[u8]) -> Option<Frame> {
        match self {
            Self::WorldTour | Self::WarriorsOfRock => {
                let body: &[u8; 27] = match bytes {
                    [0, payload @ ..] if payload.len() == 27 => payload,
                    payload if payload.len() == 27 => payload,
                    _ => return None,
                }
                .try_into()
                .ok()?;
                let b = body[0];
                Frame::read(
                    [
                        (b & 0x04, body[12]),
                        (b & 0x08, body[11]),
                        (b & 0x01, body[14]),
                        (b & 0x20, body[16]),
                        (b & 0x02, body[13]),
                        (b & 0x10, body[15]),
                    ],
                    [body[5], body[19], body[23]],
                )
            }
            Self::Xbox360 => {
                if !matches!(bytes.len(), 12 | 18) || bytes[0] & 0x40 == 0 {
                    return None;
                }
                let b = bytes[1];
                let midi = if bytes.len() == 18 {
                    [bytes[12], bytes[13], bytes[14]]
                } else {
                    [0; 3]
                };
                Frame::read(
                    [
                        (b & 0x20, bytes[7]),
                        (b & 0x80, bytes[8]),
                        (b & 0x40, bytes[9]),
                        (b & 0x02, bytes[10]),
                        (b & 0x10, bytes[6]),
                        (b & 0x01, bytes[11]),
                    ],
                    midi,
                )
            }
        }
    }
}

impl Frame {
    fn read(inputs: [(u8, u8); 6], midi: [u8; 3]) -> Option<Self> {
        let mut frame = Self::default();
        for (index, (pressed, velocity)) in inputs.into_iter().enumerate() {
            if pressed == 0 || velocity == 0 {
                continue;
            }
            if velocity > 127 {
                return None;
            }
            // Both pedals use the kick bit. Only the extended report can
            // identify the extra pedal. Never emit a second scoring edge.
            let tagged =
                Contact::ALL[index] == Contact::Kick && matches!(midi, [0x99, 100, 1..=127]);
            frame.velocities[index + usize::from(tagged)] = velocity;
        }
        Some(frame)
    }
}
