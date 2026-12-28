//! Each active effect owns a cursor in the game's timeline. Integrate whole
//! native steps and keep the fraction for the next call, including at 144 Hz.
use std::collections::HashMap;

const MAX_OBJECTS: usize = 1024;
const MAX_STEPS: u32 = 4;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(super) enum Effect {
    Strand,
    Camera,
    Flare,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Cadence {
    Film,
    Full,
}

impl Cadence {
    pub(super) fn hz(self) -> f64 {
        match self {
            Self::Film => 30.,
            Self::Full => 60.,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Sample {
    pub seconds: f64,
    pub cadence: Cadence,
}

struct Cursor {
    last: Sample,
    fraction: f64,
}

impl Cursor {
    fn start(sample: Sample) -> Self {
        // Round to the closest pose. The first poll is always a real step.
        Self {
            last: sample,
            fraction: 0.5,
        }
    }

    fn advance(&mut self, sample: Sample) -> u32 {
        let elapsed = sample.seconds - self.last.seconds;
        if sample.cadence != self.last.cadence || !(0.0..=0.25).contains(&elapsed) {
            // A cut, a seek or a reactivated object starts from its current pose.
            *self = Self::start(sample);
            return 1;
        }
        self.last = sample;
        let due = self.fraction + elapsed * sample.cadence.hz();
        self.fraction = due.fract();
        // Drop excess debt after a stall. Never run a burst on the next poll.
        (due.floor() as u32).min(MAX_STEPS)
    }
}

#[derive(Default)]
pub(super) struct AnimationClocks {
    cursors: HashMap<(Effect, u32), Cursor>,
}

impl AnimationClocks {
    pub fn clear(&mut self) {
        self.cursors.clear();
    }

    pub fn advance(&mut self, effect: Effect, object: u32, sample: Sample) -> u32 {
        let key = (effect, object);
        if let Some(cursor) = self.cursors.get_mut(&key) {
            return cursor.advance(sample);
        }
        if self.cursors.len() >= MAX_OBJECTS {
            self.cursors
                .retain(|_, cursor| (0.0..=0.25).contains(&(sample.seconds - cursor.last.seconds)));
            if self.cursors.len() >= MAX_OBJECTS {
                return 1;
            }
        }
        self.cursors.insert(key, Cursor::start(sample));
        1
    }
}

/// The flare renderer has already decided visibility and clipped the next
/// value. Only extend a single fade increment. Preserve explicit resets.
pub(super) fn fade(current: u32, next: u32, maximum: u32, steps: u32) -> u32 {
    if current > maximum || next > maximum || current.abs_diff(next) != 1 {
        return next;
    }
    if next > current {
        current.saturating_add(steps).min(maximum)
    } else {
        current.saturating_sub(steps)
    }
}

#[cfg(test)]
mod tests;
