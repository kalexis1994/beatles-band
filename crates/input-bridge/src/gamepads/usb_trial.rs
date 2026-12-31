//! Exercise an unconfigured SDL fixture through the user's saved profile.
//! Only physical button and hat events enter SDL. Observe the decoded result
//! separately, when the matching instance supplies a fresh game input report.
use super::{sdl::VirtualGuitar, trial};
use crate::benchmark::report;
use input_prompts::controls::Button::{Circle, Cross, Down, LeftBumper, Square, Triangle, Up};
use std::collections::VecDeque;

const FRETS: [&str; 5] = ["green", "red", "yellow", "blue", "orange"];
const DIRECTIONS: [&str; 2] = ["down", "up"];

pub(super) struct Device {
    joystick: VirtualGuitar,
    active: Option<Delivery>,
}

#[derive(Default)]
struct Delivery {
    fret: Option<usize>,
    direction: Option<usize>,
    expected: VecDeque<u16>,
    sent: u32,
    received: u32,
    errors: u32,
    held: bool,
}

impl Device {
    pub fn attach() -> Option<Self> {
        Some(Self {
            joystick: VirtualGuitar::attach()?,
            active: None,
        })
    }

    pub fn send(&self, action: &str, down: bool) -> bool {
        self.joystick.send(action, down)
    }

    pub fn drive(&mut self) {
        let Some(ms) = trial::running_time_ms() else {
            if let Some(mut run) = self.active.take() {
                run.update(None, |action, down| self.send(action, down));
                report(format!(
                    "guitar-end model=GenericUSB sent={} received={} errors={}",
                    run.sent, run.received, run.errors
                ));
            }
            return;
        };
        let run = self.active.get_or_insert_with(|| {
            report(format!("guitar-usb id={}", self.joystick.0.0));
            Delivery::default()
        });
        run.update(trial::sweep(ms), |action, down| {
            self.joystick.send(action, down)
        });
    }

    pub fn observe(&mut self, id: u32, buttons: u16) {
        if id == self.joystick.0.0
            && let Some(run) = &mut self.active
        {
            run.observe(buttons);
        }
    }
}

impl Delivery {
    fn update(
        &mut self,
        stroke: Option<(usize, Option<usize>)>,
        mut send: impl FnMut(&str, bool) -> bool,
    ) {
        let fret = stroke.map(|(color, _)| color);
        let direction = stroke.and_then(|(_, pick)| pick.map(|step| step % 2));
        let mut emit = |name, down| {
            if !send(name, down) {
                self.errors += 1;
            }
        };
        if self.direction != direction
            && let Some(old) = self.direction
        {
            emit(DIRECTIONS[old], false);
        }
        if self.fret != fret {
            if let Some(old) = self.fret {
                emit(FRETS[old], false);
            }
            if let Some(new) = fret {
                emit(FRETS[new], true);
            }
        }
        if self.direction != direction
            && let (Some(color), Some(pick)) = (fret, direction)
        {
            emit(DIRECTIONS[pick], true);
            self.sent += 1;
            let buttons = [Cross, Circle, Triangle, Square, LeftBumper][color] as u16
                | [Down, Up][pick] as u16;
            self.expected.push_back(buttons);
        }
        self.fret = fret;
        self.direction = direction;
    }

    fn observe(&mut self, buttons: u16) {
        let held = buttons & (Up as u16 | Down as u16) != 0;
        if held && !self.held {
            self.received += 1;
            if self.expected.pop_front() != Some(buttons) {
                self.errors += 1;
            }
            if self.received == 1 || self.received.is_multiple_of(100) {
                report(format!(
                    "guitar-strums sent={} received={} errors={}",
                    self.sent, self.received, self.errors
                ));
            }
        }
        self.held = held;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn held_polls_are_not_new_strums_and_wrong_colors_fail_even_with_matching_counts() {
        let mut run = Delivery::default();
        let mut events = Vec::new();
        for ms in [0, 40, 50, 120, 150, 220] {
            run.update(trial::sweep(ms), |name, down| {
                events.push((name.to_owned(), down));
                true
            });
        }
        assert_eq!(
            events,
            [
                ("green", true),
                ("down", true),
                ("down", false),
                ("green", false),
                ("red", true),
                ("up", true)
            ]
            .map(|(name, down)| (name.to_owned(), down))
        );
        for _ in 0..3 {
            run.observe(Cross as u16 | Down as u16);
        }
        run.observe(0);
        run.observe(Cross as u16 | Up as u16);
        assert_eq!((run.sent, run.received, run.errors), (2, 2, 1));
    }
}
