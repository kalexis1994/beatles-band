use input_prompts::controls::{Button, Device};

/// Win32 virtual keys, including the SDK's original Z/X aliases.
pub fn binding(key: u16) -> Option<(Device, Button)> {
    use Button::*;
    let button = match key {
        1 | 13 | 90 => Cross,
        2 | 27 | 88 | 8 => Circle,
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
        if key <= 4 {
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
    fn keyboard_and_mouse_match_the_legend() {
        for (mouse, key, mask) in [(1, 13, 0x4000), (2, 27, 0x2000), (4, 32, 8)] {
            assert_eq!(
                binding(mouse).map(|(d, b)| (d, b as u16)),
                Some((Device::Mouse, mask))
            );
            assert_eq!(
                binding(key).map(|(d, b)| (d, b as u16)),
                Some((Device::Keyboard, mask))
            );
        }
        assert!(binding(0).is_none());
    }
}
