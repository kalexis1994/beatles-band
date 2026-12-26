use input_prompts::controls::{Button, Device};

/// Win32 virtual keys, including the SDK's original Z/X aliases.
pub fn binding(key: u16) -> Option<(Device, Button)> {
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
            binding(27),
            Some((Device::Keyboard, Button::Circle))
        ));
        assert!(binding(2).is_none());
    }

    #[test]
    fn middle_click_and_space_start_while_left_click_uses_hit_testing() {
        assert!(matches!(binding(4), Some((Device::Mouse, Button::Start))));
        assert!(matches!(
            binding(32),
            Some((Device::Keyboard, Button::Start))
        ));
        assert!(binding(1).is_none());
    }
}
