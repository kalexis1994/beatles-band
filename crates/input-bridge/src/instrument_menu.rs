//! Menu actions and their hints are resolved from the same physical controls.
//! A MIDI input can have different instruments on different channels.
mod physical;
use crate::{
    desktop::Context,
    drum_surface::DrumSurface,
    midi_bindings::{Bank, Trigger},
    midi_profiles::{Assignment, Profile},
};
use input_prompts::{
    controls::{Button, Device},
    glyphs::{self, Glyph},
    symbols,
};
pub(crate) use physical::MenuPress;

const COLORS: [(&str, &str); 4] = [
    ("drum-green", "fret-green"),
    ("drum-red", "fret-red"),
    ("drum-yellow", "fret-yellow"),
    ("drum-blue", "fret-blue"),
];
const COLOR_BASE: u16 = 700;
const PEDAL: u16 = 708;
const ORANGE: u16 = 709;
const YELLOW_CYMBAL: u16 = 710;
const BLUE_CYMBAL: u16 = 711;
const GREEN_CYMBAL: u16 = 712;
const PAD_BASE: u16 = 720;

pub fn glyph(code: u16) -> Option<Glyph> {
    const DASH: &str =
        r##"<path d="M17 32H47" stroke="#fff1cb" stroke-width="6" stroke-linecap="round"/>"##;
    match code {
        0 => Some(Glyph {
            width: 64,
            paths: DASH.to_owned(),
        }),
        1..=248 | 256..=618 => Some(glyphs::midi(code)),
        700..=707 => {
            let (drum, fret) = COLORS[usize::from((code - COLOR_BASE) % 4)];
            symbols::artwork(if code < COLOR_BASE + 4 { drum } else { fret })
        }
        PEDAL => symbols::artwork("instrument-pedal"),
        ORANGE => symbols::artwork("fret-orange"),
        YELLOW_CYMBAL => symbols::artwork("cymbal-yellow"),
        BLUE_CYMBAL => symbols::artwork("cymbal-blue"),
        GREEN_CYMBAL => symbols::artwork("cymbal-green"),
        720..=751 => {
            let device = if code < PAD_BASE + 16 {
                Device::Xbox
            } else {
                Device::DualSense
            };
            let button = 1 << ((code - PAD_BASE) % 16);
            Some(crate::gamepad_glyph::button(device, button))
        }
        _ => input_prompts::guitar::glyph(code),
    }
}

pub fn pad_code(device: Device, bit: u16) -> u16 {
    PAD_BASE + (if device == Device::DualSense { 16 } else { 0 }) + bit.trailing_zeros() as u16
}

fn bank(route: Assignment) -> Option<Bank> {
    match route {
        Assignment::Drums => Some(Bank::Drums),
        Assignment::Guitar | Assignment::Bass => Some(Bank::Strings),
        Assignment::Off => None,
    }
}

/// Logical instrument bits are shared by the MIDI adapter and physical
/// instruments. The two middle colors follow the current navigation axis.
pub fn action(button: Button, horizontal: bool) -> Option<Button> {
    use Button::*;
    Some(match button {
        Cross | Circle | Start | Select => button,
        Triangle | Up => {
            if horizontal {
                Left
            } else {
                Up
            }
        }
        Square | Down => {
            if horizontal {
                Right
            } else {
                Down
            }
        }
        LeftBumper => Start,
        _ => return None,
    })
}

fn color(bank: Bank, button: Button) -> Option<u16> {
    use Button::*;
    let index = match button {
        Cross => 0,
        Circle => 1,
        Triangle => 2,
        Square => 3,
        LeftBumper => return Some(if bank == Bank::Drums { PEDAL } else { ORANGE }),
        _ => return None,
    };
    Some(COLOR_BASE + index + if bank == Bank::Drums { 0 } else { 4 })
}

impl Profile {
    pub fn menu_button(&self, channel: u8, key: Trigger, context: Context) -> Option<Button> {
        self.bindings.button(Bank::General, key).or_else(|| {
            // A CC is decoded as either a switch or motion, never both.
            // The hint must match the same choice as the event decoder.
            use crate::midi_motion::Axis;
            match key {
                Trigger::Control(cc) if self.bindings.uses_motion(Bank::General, Axis::Cc(cc)) => {
                    return None;
                }
                Trigger::Motion(Axis::Cc(cc), _)
                    if self
                        .bindings
                        .button(Bank::General, Trigger::Control(cc))
                        .is_some() =>
                {
                    return None;
                }
                _ => {}
            }
            let source = bank(self.route(channel))?;
            action(
                self.bindings.button(source, key)?,
                context == Context::SelectingRole,
            )
        })
    }

    /// Prefer a deliberately learned menu trigger, then the first enabled
    /// channel whose playable control still resolves to the same action.
    pub fn menu_hint(&self, target: Button) -> Option<u16> {
        let general = self.bindings.rows(Bank::General);
        for (index, pair) in general.iter().enumerate() {
            if Bank::General.button(index) == Some(target)
                && let Some(key) = pair.iter().flatten().next()
            {
                return Some(key.glyph_code());
            }
        }
        let horizontal = matches!(target, Button::Left | Button::Right);
        let context = if horizontal {
            Context::SelectingRole
        } else {
            Context::Menu
        };
        for channel in 0..16 {
            let Some(source) = bank(self.route(channel)) else {
                continue;
            };
            for (row, pair) in self.bindings.rows(source).iter().enumerate() {
                let Some(button) = source.button(row) else {
                    continue;
                };
                if action(button, horizontal) != Some(target) {
                    continue;
                }
                for &trigger in pair.iter().flatten() {
                    if self.menu_button(channel, trigger, context) == Some(target) {
                        if source == Bank::Drums {
                            match self.bindings.surface(trigger) {
                                Some(DrumSurface::YellowCymbal) => return Some(YELLOW_CYMBAL),
                                Some(DrumSurface::BlueCymbal) => return Some(BLUE_CYMBAL),
                                Some(DrumSurface::GreenCymbal) => return Some(GREEN_CYMBAL),
                                _ => (),
                            }
                        }
                        return Some(color(source, button).unwrap_or_else(|| trigger.glyph_code()));
                    }
                }
            }
            if !self.per_channel {
                break;
            }
        }
        None
    }

    pub fn menu_axis_bank(&self, channel: u8, axis: crate::midi_motion::Axis) -> Bank {
        if self.bindings.uses_axis(Bank::General, axis) {
            Bank::General
        } else {
            bank(self.route(channel)).unwrap_or(Bank::General)
        }
    }
}

pub fn instrument_hint(bank: Bank, target: Button) -> Option<u16> {
    use Button::*;
    color(
        bank,
        match target {
            Left | Up => Triangle,
            Right | Down => Square,
            Cross | Circle => target,
            Start => LeftBumper,
            _ => return None,
        },
    )
}

#[cfg(test)]
mod tests;
