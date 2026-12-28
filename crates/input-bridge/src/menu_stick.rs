//! A left stick supplies a single menu direction per controller. The game
//! consumes button edges, so repeats include a short release between presses.
use input_prompts::controls::Button;
use std::time::{Duration, Instant};

const ENGAGE: i16 = 64;
const RELEASE: i16 = 40;
const AXIS_MARGIN: i16 = 18;
const REPEAT_DELAY: Duration = Duration::from_millis(380);
const REPEAT_INTERVAL: Duration = Duration::from_millis(110);
const PRESS_TIME: Duration = Duration::from_millis(52);

const DIRECTIONS: u16 =
    Button::Up as u16 | Button::Down as u16 | Button::Left as u16 | Button::Right as u16;

#[derive(Default)]
pub(crate) struct MenuStick {
    held: Option<(Button, Instant)>,
}

impl crate::Input {
    pub(crate) fn uses_menu_stick(&self, port: usize) -> bool {
        self.lobby.is_gamepad(port) && !self.menu.playing() && self.pad_capture.is_none()
    }
}

impl MenuStick {
    pub fn buttons(&mut self, axes: [u8; 2], physical: u16, now: Instant) -> u16 {
        let Some(direction) = self.direction(axes) else {
            self.held = None;
            return physical;
        };
        if physical & DIRECTIONS != 0 {
            self.held = None;
            return physical;
        }
        let pressed = match self.held {
            Some((previous, since)) if previous == direction => {
                let elapsed = now.saturating_duration_since(since);
                elapsed < PRESS_TIME
                    || (elapsed >= REPEAT_DELAY
                        && (elapsed - REPEAT_DELAY).as_millis() % REPEAT_INTERVAL.as_millis()
                            < PRESS_TIME.as_millis())
            }
            _ => {
                self.held = Some((direction, now));
                true
            }
        };
        if pressed {
            physical | direction as u16
        } else {
            physical
        }
    }

    fn direction(&self, [x, y]: [u8; 2]) -> Option<Button> {
        let x = i16::from(x) - 128;
        let y = i16::from(y) - 128;
        let horizontal = if x < 0 { Button::Left } else { Button::Right };
        let vertical = if y < 0 { Button::Up } else { Button::Down };
        if let Some((held, _)) = self.held {
            for (candidate, main, other) in [(horizontal, x, y), (vertical, y, x)] {
                if held == candidate
                    && main.abs() >= RELEASE
                    && other.abs() < (main.abs() + AXIS_MARGIN).max(ENGAGE)
                {
                    return Some(held);
                }
            }
        }
        if x.abs().max(y.abs()) < ENGAGE {
            return None;
        }
        Some(if x.abs() > y.abs() {
            horizontal
        } else {
            vertical
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Button::*;

    #[test]
    fn ignores_drift_and_holds_one_axis_through_diagonal_noise() {
        let mut stick = MenuStick::default();
        let start = Instant::now();
        for (axes, expected) in [
            ([127, 128], 0),
            ([65, 128], 0),
            ([64, 128], Left as u16),
            ([50, 40], Left as u16),
            ([50, 0], Up as u16),
            ([128, 88], Up as u16),
            ([128, 89], 0),
            ([255, 128], Right as u16),
            ([128, 255], Down as u16),
        ] {
            assert_eq!(stick.buttons(axes, 0, start), expected);
        }
    }

    #[test]
    fn repeats_are_timed_and_physical_directions_win() {
        let mut stick = MenuStick::default();
        let start = Instant::now();
        let cross = Cross as u16;
        for (ms, pulse) in [
            (0, true),
            (51, true),
            (52, false),
            (379, false),
            (380, true),
            (450, false),
            (490, true),
        ] {
            let buttons = stick.buttons([128, 255], cross, start + Duration::from_millis(ms));
            assert_eq!(buttons, if pulse { cross | Down as u16 } else { cross });
        }
        assert_eq!(stick.buttons([128, 255], Up as u16, start), Up as u16);
    }
}
