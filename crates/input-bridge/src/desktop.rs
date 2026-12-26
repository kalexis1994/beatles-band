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

    pub fn binding(self, key: u16) -> Option<(Device, Button)> {
        match self {
            Self::Menu => menu_binding(key),
            Self::SelectingRole => match key {
                0x70 | 13 => Some((Device::Keyboard, Button::Cross)),
                27 | 32 | 9 | 37 | 39 => menu_binding(key),
                _ => None,
            },
            Self::PlayingDrums => {
                // Red, yellow, blue and green pads, then the kick pedal.
                let button = match key {
                    0x70 | 65 => Button::Circle,
                    0x71 | 83 => Button::Triangle,
                    0x72 | 68 => Button::Square,
                    0x73 | 70 => Button::Cross,
                    0x74 | 32 => Button::LeftBumper,
                    27 => Button::Start,
                    _ => return None,
                };
                Some((Device::Keyboard, button))
            }
            Self::PlayingGuitar => {
                let action = GUITAR_BINDINGS
                    .iter()
                    .find(|(_, keys)| keys.contains(&key))?
                    .0;
                let device = if matches!(key, 1 | 2 | 4) {
                    Device::Mouse
                } else {
                    Device::Keyboard
                };
                Some((device, action.button()))
            }
        }
    }
}

use GuitarAction::*;

// Win32 virtual keys. Each action can have multiple simultaneous sources.
// The main row uses F1..F5. The second row follows the reversed PC layout.
const GUITAR_BINDINGS: &[(GuitarAction, &[u16])] = &[
    (Green, &[0x70, b'V' as u16]),
    (Red, &[0x71, b'C' as u16]),
    (Yellow, &[0x72, b'X' as u16]),
    (Blue, &[0x73, b'Z' as u16]),
    (Orange, &[0x74, 0xa0]),     // Left Shift
    (StrumUp, &[38, 2, 0xa1]),   // Up, right click, Right Shift
    (StrumDown, &[40, 1, 0xbf]), // Down, left click, US slash
    (Beatlemania, &[9, 4]),      // Tab, middle click
    (Pause, &[27, 32]),          // Escape, Space
];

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
    Some((
        if key == 4 {
            Device::Mouse
        } else {
            Device::Keyboard
        },
        button,
    ))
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
