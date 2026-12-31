//! A five-fret joystick has no universal button order. Match a user-supplied
//! mapping before interpreting any button or axis as a musical control.
use crate::guitar::Player;
use input_prompts::controls::Button;
use serde::{Deserialize, Serialize};
pub(crate) mod learning;
use std::time::Instant;

mod profiles;
pub(super) use profiles::Profiles;
#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Mapping {
    frets: [u8; 5],
    strum: Strum,
    start: Option<u8>,
    select: Option<u8>,
    whammy: Option<Whammy>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(untagged, deny_unknown_fields)]
enum Strum {
    Hat {
        hat: u8,
    },
    Axis {
        axis: u8,
        up_threshold: i16,
        down_threshold: i16,
    },
    Buttons {
        up: u8,
        down: u8,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Whammy {
    axis: u8,
    rest: i16,
    full: i16,
}

impl Whammy {
    fn normalize(self, value: i16) -> u8 {
        let distance = i32::from(value) - i32::from(self.rest);
        let travel = i32::from(self.full) - i32::from(self.rest);
        (distance * 255 / travel).clamp(0, 255) as u8
    }
}

pub(super) trait Controls {
    fn button(&self, index: u8) -> bool;
    fn hat(&self, index: u8) -> u8;
    fn axis(&self, index: u8) -> i16;
}

impl Mapping {
    pub(super) fn validate(self, buttons: i32, hats: i32, axes: i32) -> Result<(), &'static str> {
        let mut used = [false; 256];
        let mut reserve = |index: u8| {
            if i32::from(index) >= buttons {
                return Err("button outside the joystick's range");
            }
            if std::mem::replace(&mut used[usize::from(index)], true) {
                return Err("button assigned more than once");
            }
            Ok(())
        };
        for index in self.frets.into_iter().chain(self.start).chain(self.select) {
            reserve(index)?;
        }
        if let Some(whammy) = self.whammy
            && (i32::from(whammy.axis) >= axes || whammy.rest == whammy.full)
        {
            return Err("invalid whammy axis or travel");
        }
        match self.strum {
            Strum::Buttons { up, down } => {
                reserve(up)?;
                reserve(down)?;
            }
            Strum::Hat { hat } if i32::from(hat) >= hats => return Err("missing strum hat"),
            Strum::Axis {
                axis,
                up_threshold,
                down_threshold,
            } if i32::from(axis) >= axes
                || self.whammy.is_some_and(|w| w.axis == axis)
                || i32::from(up_threshold) * i32::from(down_threshold) >= 0 =>
            {
                return Err("strum needs a separate axis with opposite thresholds");
            }
            _ => {}
        }
        Ok(())
    }

    pub(super) fn sample(self, input: &impl Controls, player: &mut Player, now: Instant) {
        let (up, down, left, right) = match self.strum {
            Strum::Hat { hat } => {
                let direction = input.hat(hat);
                (
                    direction & 1 != 0,
                    direction & 4 != 0,
                    direction & 8 != 0,
                    direction & 2 != 0,
                )
            }
            Strum::Buttons { up, down } => (input.button(up), input.button(down), false, false),
            Strum::Axis {
                axis,
                up_threshold,
                down_threshold,
            } => {
                let value = input.axis(axis);
                let reached = |limit| {
                    if limit > 0 {
                        value >= limit
                    } else {
                        value <= limit
                    }
                };
                (reached(up_threshold), reached(down_threshold), false, false)
            }
        };
        let mut navigation = 0;
        for (held, button) in [
            (up && !down, Button::Up),
            (down && !up, Button::Down),
            (left && !right, Button::Left),
            (right && !left, Button::Right),
            (self.start.is_some_and(|i| input.button(i)), Button::Start),
            (self.select.is_some_and(|i| input.button(i)), Button::Select),
        ] {
            if held {
                navigation |= button as u16;
            }
        }
        let whammy = self.whammy.map_or(0, |w| w.normalize(input.axis(w.axis)));
        player.push_standard(self.frets.map(|i| input.button(i)), navigation, whammy, now);
    }
}
