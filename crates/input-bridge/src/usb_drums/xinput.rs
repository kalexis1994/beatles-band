//! The 12-byte XINPUT_GAMEPAD payload excludes the packet sequence number.
//! See the four- and five-lane Xbox 360 references in the instrument plan.
use super::{Button, Hero, Kit, Player, face_buttons, observe_cymbals, report};
use std::time::Instant;

#[cfg(test)]
mod tests;

impl Player {
    pub(crate) fn push_xinput(&mut self, bytes: &[u8; 12], at: Instant) -> bool {
        let buttons = u16::from_le_bytes([bytes[0], bytes[1]]);
        let navigation = navigation(buttons);
        let colors = colors(buttons);
        let mut menu = face_buttons(colors);
        let kick = buttons & 0x0100 != 0;
        match &mut self.kit {
            Kit::Rock {
                model: Some(model),
                pending,
                ..
            } => {
                let second_pedal = buttons & 0x0040 != 0;
                let frame = model.contacts(report::Contacts {
                    colors,
                    pad: buttons & 0x0080 != 0,
                    cymbal: buttons & 0x0200 != 0,
                    pedals: u8::from(kick) | (u8::from(second_pedal) << 1),
                    navigation,
                    velocities: velocities(bytes),
                });
                observe_cymbals(&mut self.paired, &frame);
                menu |= frame.navigation;
                if frame.pedals != 0 {
                    menu |= Button::LeftBumper as u16;
                }
                pending.push(frame, at);
            }
            Kit::Hero {
                model: Hero::Xbox360,
                pending,
                ..
            } => {
                // L3 is a permanent protocol marker on Guitar Hero kits.
                let Some(frame) = Hero::Xbox360.decode(bytes) else {
                    return false;
                };
                pending.push(frame, at);
                menu |= navigation;
                if kick {
                    menu |= Button::LeftBumper as u16;
                }
                if buttons & 0x0200 != 0 {
                    menu |= Button::Cross as u16;
                }
            }
            _ => return false,
        }
        self.update_buttons(menu);
        true
    }
}

fn colors(buttons: u16) -> u8 {
    // Normalize B, Y, X, A to the four physical lanes in chart order.
    [0x2000, 0x8000, 0x4000, 0x1000]
        .into_iter()
        .zip(report::COLORS)
        .filter(|(bit, _)| buttons & bit != 0)
        .fold(0, |bits, (_, color)| bits | color)
}

fn navigation(buttons: u16) -> u16 {
    [
        Button::Up,
        Button::Down,
        Button::Left,
        Button::Right,
        Button::Start,
        Button::Select,
    ]
    .into_iter()
    .enumerate()
    .filter(|(index, _)| buttons & (1 << index) != 0)
    .fold(0, |bits, (_, button)| bits | button as u16)
}

fn velocities(bytes: &[u8; 12]) -> [u8; 4] {
    // The four signed stick fields carry 15-bit pressure. Red and blue
    // approach zero on harder hits, yellow and green approach minus one.
    std::array::from_fn(|lane| {
        let offset = 4 + lane * 2;
        let raw = u16::from_le_bytes([bytes[offset], bytes[offset + 1]]);
        let intensity = if lane % 2 == 0 { !raw } else { raw };
        ((intensity & 0x7fff) >> 7) as u8
    })
}
