//! Learn a control from the selected endpoint. Separate channels may report
//! the same CC number with different initial positions.
use super::{Bank, Cell, Message, Trigger};
use crate::{
    midi_bindings::{STRUM_DOWN, STRUM_UP, WHAMMY},
    midi_motion::{Axis, Motion, Travel},
};
use std::{collections::BTreeMap, time::Instant};

#[derive(Default)]
pub(super) struct Capture {
    positions: BTreeMap<(u8, Axis), u16>,
    motions: BTreeMap<(u8, Axis), Motion>,
    started: Option<Instant>,
}

impl Capture {
    pub fn observe(&mut self, channel: u8, event: Message) {
        if let Message::Axis(axis, value) = event {
            self.positions.insert((channel, axis), value);
        }
    }

    pub fn learn(
        &mut self,
        Cell(bank, row, _): Cell,
        started: Instant,
        channel: u8,
        event: Message,
    ) -> Option<Trigger> {
        if self.started != Some(started) {
            self.motions.clear();
            self.started = Some(started);
        }
        let (axis, value) = match event {
            Message::Press(key, _) => return Some(key),
            Message::Axis(axis, value) => (axis, value),
            _ => return None,
        };
        let id = (channel, axis);
        let previous = self.positions.insert(id, value);
        let motion = self
            .motions
            .entry(id)
            .or_insert_with(|| Motion::at(previous));
        let full = bank == Bank::Strings && row == WHAMMY;
        if axis == Axis::Pitch {
            // Ignore the spring returning to zero, including fine center jitter.
            if value.abs_diff(8192) < 512
                || previous.is_some_and(|old| {
                    (old >= 8192) == (value >= 8192) && old.abs_diff(8192) >= value.abs_diff(8192)
                })
            {
                return None;
            }
            let travel = if full {
                Travel::Full
            } else if value > 8192 {
                Travel::Rising
            } else {
                Travel::Falling
            };
            return Some(Trigger::Motion(axis, travel));
        }
        if let Axis::Cc(number) = axis
            && value == 127
            && !full
            && previous.is_none_or(|v| v == 0)
            && !(bank == Bank::Strings && matches!(row, STRUM_UP | STRUM_DOWN))
        {
            return Some(Trigger::Control(number));
        }
        motion.update(axis, value);
        let direction = motion.active?;
        Some(Trigger::Motion(
            axis,
            if full { Travel::Full } else { direction },
        ))
    }
}
