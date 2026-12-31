//! Capture a single intentional gesture, including its release, for each step.
//! This runs at the joystick polling rate, independently of the UI frame rate.
use super::{Controls, Mapping, Strum, Whammy};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Gesture {
    Button(u8),
    Hat(u8, u8),
    Axis { index: u8, rest: i16, peak: i16 },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Feedback {
    #[default]
    Waiting,
    Release,
    Duplicate,
    Invalid,
}

pub(crate) const STRUM_UP: usize = 5;
const STRUM_DOWN: usize = 6;
pub(crate) const OPTIONAL: usize = 7;
pub(crate) const WHAMMY: usize = 9;
pub(crate) const COUNT: usize = WHAMMY + 1;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Progress {
    pub step: usize,
    pub feedback: Feedback,
    pub assignments: [Option<Gesture>; COUNT],
}

impl Progress {
    pub fn can_skip(self) -> bool {
        (OPTIONAL..COUNT).contains(&self.step) && self.feedback != Feedback::Release
    }

    pub(in crate::gamepads) fn mapping(self) -> Option<Mapping> {
        if self.step != COUNT {
            return None;
        }
        let button = |step: usize| match self.assignments[step]? {
            Gesture::Button(index) => Some(index),
            _ => None,
        };
        let whammy = match self.assignments[WHAMMY] {
            None => None,
            Some(Gesture::Axis { index, rest, peak }) => Some(Whammy {
                axis: index,
                rest,
                full: peak,
            }),
            _ => return None,
        };
        Some(Mapping {
            frets: [button(0)?, button(1)?, button(2)?, button(3)?, button(4)?],
            strum: strum(self.assignments[STRUM_UP]?, self.assignments[STRUM_DOWN]?)?,
            start: button(7),
            select: button(8),
            whammy,
        })
    }
}

fn strum(up: Gesture, down: Gesture) -> Option<Strum> {
    use Gesture::*;
    match (up, down) {
        (Button(up), Button(down)) if up != down => Some(Strum::Buttons { up, down }),
        (Hat(hat, 1), Hat(other, 4)) if hat == other => Some(Strum::Hat { hat }),
        (
            Axis {
                index: axis,
                peak: up,
                ..
            },
            Axis {
                index, peak: down, ..
            },
        ) if axis == index && down.unsigned_abs() >= TRAVEL && up.signum() != down.signum() => {
            Some(Strum::Axis {
                axis,
                up_threshold: up / 2,
                down_threshold: down / 2,
            })
        }
        _ => None,
    }
}

pub(in crate::gamepads) struct Learner {
    pub progress: Progress,
    buttons: usize,
    hats: usize,
    rest: Vec<i16>,
    armed: bool,
    pending: Option<Gesture>,
}

// SDL joystick axes are signed 16-bit values. Ignore stick drift and require
// a smaller return threshold so jitter does not generate a second gesture.
const TRAVEL: u16 = 8192;
const RELEASE: u16 = 3500;

impl Learner {
    pub fn new(input: &impl Controls, buttons: usize, hats: usize, axes: usize) -> Self {
        Self {
            progress: Progress::default(),
            buttons,
            hats,
            rest: (0..axes).map(|i| input.axis(i as u8)).collect(),
            armed: false,
            pending: None,
        }
    }

    pub fn skip(&mut self, step: usize) {
        if self.progress.step == step && self.progress.can_skip() && self.pending.is_none() {
            self.progress.step += 1;
            self.progress.feedback = Feedback::Waiting;
        }
    }

    pub fn sample(&mut self, input: &impl Controls) {
        let step = self.progress.step;
        if step == COUNT {
            return;
        }
        let mut gestures = (0..self.buttons)
            .filter_map(|i| {
                let index = i as u8;
                input.button(index).then_some(Gesture::Button(index))
            })
            .chain((0..self.hats).filter_map(|i| {
                let value = input.hat(i as u8);
                (value != 0).then_some(Gesture::Hat(i as u8, value))
            }));
        let digital = gestures.next();
        let multiple = gestures.next().is_some();
        let mut axis = None;
        let mut neutral = digital.is_none();
        for (i, &rest) in self.rest.iter().enumerate() {
            let index = i as u8;
            let value = input.axis(index);
            let travel = value.abs_diff(rest);
            neutral &= travel <= RELEASE;
            if travel >= TRAVEL && axis.is_none() {
                axis = Some(Gesture::Axis {
                    index,
                    rest,
                    peak: value,
                });
            }
        }
        if neutral {
            if let Some(gesture) = self.pending.take() {
                self.progress.assignments[step] = Some(gesture);
                self.progress.step += 1;
                self.progress.feedback = Feedback::Waiting;
            }
            self.armed = true;
            return;
        }
        if !self.armed {
            if let Some(Gesture::Axis { index, rest, peak }) = &mut self.pending {
                let value = input.axis(*index);
                if (value > *rest) == (*peak > *rest)
                    && value.abs_diff(*rest) > peak.abs_diff(*rest)
                {
                    *peak = value;
                }
            }
            return;
        }
        let Some(gesture) = digital.or(axis) else {
            return;
        };
        self.armed = false;
        self.progress.feedback = if multiple {
            Feedback::Invalid
        } else {
            self.check(gesture)
        };
        if self.progress.feedback == Feedback::Release {
            self.pending = Some(gesture);
        }
    }

    fn check(&self, gesture: Gesture) -> Feedback {
        use Gesture::*;
        let assigned = &self.progress.assignments;
        if assigned.contains(&Some(gesture)) {
            return Feedback::Duplicate;
        }
        let valid = match self.progress.step {
            STRUM_UP => match gesture {
                Button(_) | Hat(_, 1) => true,
                Axis { rest, peak, .. } => {
                    rest.unsigned_abs() <= RELEASE && peak.unsigned_abs() >= TRAVEL
                }
                _ => false,
            },
            STRUM_DOWN => assigned[STRUM_UP]
                .and_then(|up| strum(up, gesture))
                .is_some(),
            WHAMMY => matches!(gesture,Axis{index,..}
                if !matches!(assigned[STRUM_UP],Some(Axis{index:used,..}) if used==index)),
            _ => matches!(gesture, Button(_)),
        };
        if valid {
            Feedback::Release
        } else {
            Feedback::Invalid
        }
    }
}
