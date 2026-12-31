//! Exercise an unconfigured SDL fixture through the user's saved profile.
//! Only raw button, axis and hat events enter SDL. Observe the decoded result
//! separately, when the matching instance supplies a fresh game input report.
use super::{sdl::VirtualGuitar, trial, usb_layout::Layout};
use crate::benchmark::report;
use crate::guitar::Snapshot;
use input_prompts::controls::Button::{Circle, Cross, Down, LeftBumper, Square, Triangle, Up};
use std::collections::VecDeque;

const FRETS: [&str; 5] = ["green", "red", "yellow", "blue", "orange"];
const DIRECTIONS: [&str; 2] = ["down", "up"];

// Check intermediate travel too. A digital toggle would pass an endpoint-only test.
const BENDS: [u8; 8] = [0, 64, 128, 192, 255, 192, 128, 64];

pub(super) struct Device {
    joystick: VirtualGuitar,
    active: Option<Delivery>,
}

#[derive(Default)]
struct Delivery {
    fret: Option<usize>,
    direction: Option<usize>,
    expected: VecDeque<Snapshot>,
    levels: u8,
    sent: u32,
    received: u32,
    errors: u32,
    held: bool,
}

impl Device {
    pub fn attach(layout: Layout) -> Option<Self> {
        Some(Self {
            joystick: VirtualGuitar::attach(layout)?,
            active: None,
        })
    }

    pub fn layout(&self) -> &'static str {
        self.joystick.layout.command
    }

    pub fn send(&self, action: &str, down: bool) -> bool {
        self.joystick.send(action, down)
    }

    pub fn drive(&mut self) {
        let Some(ms) = trial::running_time_ms() else {
            if let Some(mut run) = self.active.take() {
                run.update(None, |action, down| self.send(action, down));
                if !self.joystick.bend(0) || run.levels != 0b11111 {
                    run.errors += 1;
                }
                report(format!(
                    "guitar-whammy layout={} levels={}/5",
                    self.layout(),
                    run.levels.count_ones()
                ));
                report(format!(
                    "guitar-end model=GenericUSB sent={} received={} errors={}",
                    run.sent, run.received, run.errors
                ));
            }
            return;
        };
        self.drive_at(ms);
    }

    fn drive_at(&mut self, ms: u32) {
        let run = self.active.get_or_insert_with(|| {
            report(format!("guitar-usb id={}", self.joystick.id.0));
            Delivery::default()
        });
        let stroke = trial::sweep(ms);
        if let Some((_, Some(step))) = stroke
            && run.direction != Some(step % 2)
            && !self.joystick.bend(BENDS[step % BENDS.len()])
        {
            run.errors += 1;
        }
        run.update(stroke, |action, down| self.joystick.send(action, down));
    }

    pub fn observe(&mut self, id: u32, input: Snapshot) {
        if id == self.joystick.id.0
            && let Some(run) = &mut self.active
        {
            run.observe(input);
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
            && let Some((color, Some(step))) = stroke
        {
            let pick = step % 2;
            emit(DIRECTIONS[pick], true);
            self.sent += 1;
            let buttons = [Cross, Circle, Triangle, Square, LeftBumper][color] as u16
                | [Down, Up][pick] as u16;
            self.expected.push_back(Snapshot {
                buttons,
                whammy: BENDS[step % BENDS.len()],
                ..Snapshot::default()
            });
        }
        self.fret = fret;
        self.direction = direction;
    }

    fn observe(&mut self, input: Snapshot) {
        let held = input.buttons & (Up as u16 | Down as u16) != 0;
        if held && !self.held {
            self.received += 1;
            match self.expected.pop_front() {
                Some(expected)
                    if expected.buttons == input.buttons
                        && expected.whammy.abs_diff(input.whammy) <= 1 =>
                {
                    self.levels |= 1 << expected.whammy.div_ceil(64);
                }
                _ => self.errors += 1,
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

// Called by the serialized SDL test with the reopened, menu-trained controller.
#[cfg(test)]
pub(super) fn verify_sweep(joystick: VirtualGuitar, mut read: impl FnMut() -> Snapshot) {
    let id = joystick.id.0;
    let mut device = Device {
        joystick,
        active: None,
    };
    for ms in (0..180_000).step_by(17) {
        device.drive_at(ms);
        device.observe(id, read());
    }
    let run = device.active.as_ref().unwrap();
    assert_eq!(
        (run.sent, run.received, run.errors),
        (1000, 1000, 0),
        "{}",
        device.layout()
    );
    assert_eq!(run.levels.count_ones(), 5);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intermediate_bend_cannot_be_replaced_by_a_digital_toggle() {
        let mut run = Delivery::default();
        for step in 0..8 {
            run.update(Some((0, Some(step))), |_, _| true);
            run.observe(Snapshot {
                buttons: Cross as u16 | [Down, Up][step % 2] as u16,
                whammy: if step == 0 { 0 } else { 255 },
                ..Snapshot::default()
            });
            run.update(None, |_, _| true);
            run.observe(Snapshot::default());
        }
        assert_eq!((run.sent, run.received, run.errors), (8, 8, 6));
        assert_eq!(run.levels.count_ones(), 2);
    }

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
            run.observe(Snapshot {
                buttons: Cross as u16 | Down as u16,
                whammy: 0,
                ..Snapshot::default()
            });
        }
        run.observe(Snapshot::default());
        run.observe(Snapshot {
            buttons: Cross as u16 | Up as u16,
            whammy: 64,
            ..Snapshot::default()
        });
        assert_eq!((run.sent, run.received, run.errors), (2, 2, 1));
    }
}
