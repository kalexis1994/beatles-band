use crate::instrument::{GuitarAction, Instrument};
use input_prompts::controls::{Button, Device};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Context {
    #[default]
    Menu,
    SelectingRole,
    PlayingGuitar,
    PlayingDrums,
}

impl Context {
    pub fn for_screen(instrument: Instrument, playing: bool) -> Self {
        match (instrument, playing) {
            (Instrument::Guitar, true) => Self::PlayingGuitar,
            (Instrument::Drums, true) => Self::PlayingDrums,
            _ => Self::Menu,
        }
    }

    pub fn fixed_binding(self, key: u16) -> Option<(Device, Button)> {
        match self {
            Self::Menu => menu_binding(key),
            Self::SelectingRole => match key {
                0x70 | 13 => Some((Device::Keyboard, Button::Cross)),
                27 | 32 | 9 | 37 | 39 => menu_binding(key),
                _ => None,
            },
            Self::PlayingDrums => (key == 27).then_some((Device::Keyboard, Button::Start)),
            Self::PlayingGuitar => {
                // Preserve extra shortcuts outside the editable pair.
                let action = match key {
                    0xa1 => GuitarAction::StrumUp,
                    0xbf => GuitarAction::StrumDown,
                    27 | 32 => GuitarAction::Pause,
                    _ => return None,
                };
                Some((Device::Keyboard, action.button()))
            }
        }
    }
}

pub fn key_device(key: u16) -> Device {
    match key {
        1 | 2 | 4 => Device::Mouse,
        _ => Device::Keyboard,
    }
}

/// Win32 virtual keys, including the SDK's original Z/X aliases.
fn menu_binding(key: u16) -> Option<(Device, Button)> {
    use Button::*;
    let button = match key {
        13 | 90 => Cross,
        27 | 88 | 8 => Circle,
        4 | 32 => Start,
        9 => Select,
        37 => Left,
        38 => Up,
        39 => Right,
        40 => Down,
        65 => Square,
        83 => Triangle,
        81 => LeftBumper,
        87 => RightBumper,
        49 => LeftTrigger,
        50 => RightTrigger,
        _ => return None,
    };
    Some((key_device(key), button))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn escape_goes_back_and_right_click_is_unbound() {
        assert!(matches!(
            menu_binding(27),
            Some((Device::Keyboard, Button::Circle))
        ));
        assert!(menu_binding(2).is_none());
    }

    #[test]
    fn middle_click_and_space_start_while_left_click_uses_hit_testing() {
        assert!(matches!(
            menu_binding(4),
            Some((Device::Mouse, Button::Start))
        ));
        assert!(matches!(
            menu_binding(32),
            Some((Device::Keyboard, Button::Start))
        ));
        assert!(menu_binding(1).is_none());
    }
}
