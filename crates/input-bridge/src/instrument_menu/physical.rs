//! Resolve remapped face buttons without stealing Start, Select or navigation.
//! The same map drives the reported bits and the physical icons.
use super::{Bank, Button, Device, action, instrument_hint, pad_code};
use crate::{instrument_bindings::InstrumentKeys, local_lobby::LocalLobby};
use band_lobby::{DeviceKind, PerformanceRole};

const FACES: [Button; 4] = [
    Button::Cross,
    Button::Circle,
    Button::Triangle,
    Button::Square,
];
const RESERVED: u16 = Button::Start as u16
    | Button::Select as u16
    | Button::Up as u16
    | Button::Down as u16
    | Button::Left as u16
    | Button::Right as u16;

#[derive(Clone, Copy)]
pub(crate) enum Physical {
    Instrument(Bank, Option<input_prompts::guitar::Style>),
    Pad(Device, [u16; 4]),
}

impl LocalLobby {
    pub(crate) fn physical_menu(&self, port: usize) -> Option<Physical> {
        match self.kind(port)? {
            DeviceKind::Drums => Some(Physical::Instrument(Bank::Drums, None)),
            DeviceKind::Guitar => Some(Physical::Instrument(
                Bank::Strings,
                self.profiles.guitars[port],
            )),
            DeviceKind::Gamepad => {
                let layout = self.profiles.layout(port)?;
                let group = match self.player(port)?.role {
                    PerformanceRole::Drums => InstrumentKeys::Drums,
                    PerformanceRole::Guitar | PerformanceRole::Bass => InstrumentKeys::Strings,
                    PerformanceRole::Vocals => return None,
                };
                let original = FACES.map(|button| button as u16);
                let mut sources = original;
                for (row, &bit) in layout.buttons(group).iter().take(4).enumerate() {
                    let target = FACES
                        .iter()
                        .position(|&button| Some(button) == group.button(row))?;
                    if bit & RESERVED != 0 {
                        continue;
                    }
                    if let Some(previous) = sources.iter().position(|&source| source == bit) {
                        sources.swap(previous, target);
                    } else {
                        sources[target] = bit;
                    }
                }
                (sources != original).then(|| Physical::Pad(self.profiles.prompts(port), sources))
            }
            _ => None,
        }
    }
}

impl Physical {
    pub fn buttons(self, raw: u16, horizontal: bool) -> u16 {
        match self {
            Self::Instrument(bank, _) => {
                let mut result = raw;
                let strum = [Button::Up, Button::Down]
                    .into_iter()
                    .filter(|_| bank == Bank::Strings);
                for color in FACES.into_iter().chain([Button::LeftBumper]).chain(strum) {
                    if raw & color as u16 != 0
                        && let Some(command) = action(color, horizontal)
                    {
                        result = (result & !(color as u16)) | command as u16;
                    }
                }
                result
            }
            Self::Pad(_, sources) => {
                let mut passthrough = raw;
                let mut pressed = 0;
                for (source, target) in sources.into_iter().zip(FACES) {
                    passthrough &= !(source | target as u16);
                    if raw & source != 0 {
                        pressed |= target as u16;
                    }
                }
                passthrough | pressed
            }
        }
    }

    pub fn hint(self, button: Button) -> Option<u16> {
        match self {
            Self::Instrument(_, Some(style)) => {
                use Button::*;
                style.code(match button {
                    Cross => 0,
                    Circle => 1,
                    Triangle | Left | Up => 2,
                    Square | Right | Down => 3,
                    LeftBumper | Start => 4,
                    Select => 5,
                    _ => return None,
                })
            }
            Self::Instrument(bank, None) => instrument_hint(bank, button),
            Self::Pad(device, sources) => {
                if button == Button::RightBumper && sources.contains(&(button as u16)) {
                    return None;
                }
                let bit = FACES
                    .iter()
                    .position(|&face| face == button)
                    .map_or(button as u16, |index| sources[index]);
                Some(pad_code(device, bit))
            }
        }
    }
}

/// Joining or changing role can change the layout while a button is down.
/// Finish that gesture with the original mapping to avoid a synthetic edge.
#[derive(Default)]
pub(crate) struct MenuPress {
    held: bool,
    mapping: Option<Physical>,
}

impl MenuPress {
    pub fn translate(&mut self, raw: u16, mapping: Option<Physical>, horizontal: bool) -> u16 {
        if !self.held {
            self.mapping = mapping;
        }
        self.held = raw != 0;
        self.mapping
            .map_or(raw, |menu| menu.buttons(raw, horizontal))
    }
}
