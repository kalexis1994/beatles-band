//! One USB receiver owns one contact history. The reader decodes the wire
//! format, but only a fresh pad poll can resolve a shared lane against the chart.
#[cfg(test)]
mod tests;
#[cfg(any(windows, test))]
mod xinput;

use crate::{
    drum_surface::Targets,
    guitar_hero_drums::{self as hero, Model as Hero},
    rock_band_drums::{
        self as rock, Model as Rock,
        report::{self, COLORS},
    },
};
use input_prompts::controls::Button;
use std::{collections::VecDeque, time::Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Model {
    RockBand(Option<Rock>),
    GuitarHero(Hero),
}

impl Model {
    pub fn identify(vendor: u16, product: u16, revision: u16) -> Option<Self> {
        Some(match (vendor, product) {
            (0x12ba, 0x0210) => Self::RockBand(match revision {
                0x1000 => Some(Rock::Rb1),
                0x0200 => Some(Rock::Rb2),
                _ => None,
            }),
            (0x1bad, 0x0005) => Self::RockBand(Some(Rock::Rb1)),
            (0x1bad, 0x3110) => Self::RockBand(Some(Rock::Rb2)),
            (0x12ba, 0x0120) => Self::GuitarHero(if revision == 5 {
                Hero::WarriorsOfRock
            } else {
                Hero::WorldTour
            }),
            _ => return None,
        })
    }
}

#[derive(Default)]
struct Pending<F>(VecDeque<(F, Instant)>);

impl<F: PartialEq> Pending<F> {
    fn take_latest(&mut self) -> Option<F> {
        let latest = self.0.pop_back();
        self.0.clear();
        latest.map(|(frame, _)| frame)
    }

    fn push(&mut self, frame: F, at: Instant) {
        if self.0.back().is_some_and(|(last, _)| *last == frame) {
            return;
        }
        // Keep releases between identical hits and bound backlog during stalls.
        if self.0.len() == 32 {
            self.0.pop_front();
        }
        self.0.push_back((frame, at));
    }
}

enum Kit {
    Rock {
        model: Option<Rock>,
        pending: Pending<rock::report::Frame>,
        receiver: rock::receiver::Receiver,
    },
    Hero {
        model: Hero,
        pending: Pending<hero::report::Frame>,
        receiver: hero::receiver::Receiver,
    },
}

pub(crate) struct Player {
    kit: Kit,
    paired: [bool; 3],
    held: u16,
    pressed: u16,
}

impl Player {
    pub fn new(model: Model) -> Self {
        let kit = match model {
            Model::RockBand(model) => Kit::Rock {
                model,
                pending: Pending::default(),
                receiver: Default::default(),
            },
            Model::GuitarHero(model) => Kit::Hero {
                model,
                pending: Pending::default(),
                receiver: Default::default(),
            },
        };
        Self {
            kit,
            paired: [false, false, matches!(model, Model::GuitarHero(_))],
            held: 0,
            pressed: 0,
        }
    }

    pub fn paired_lanes(&self) -> [bool; 3] {
        self.paired
    }

    pub fn start(&self) -> bool {
        (self.held | self.pressed) & Button::Start as u16 != 0
    }

    pub fn push(&mut self, bytes: &[u8], at: Instant) -> bool {
        let body = match bytes {
            [0, body @ ..] if body.len() == 27 => body,
            body if body.len() == 27 => body,
            _ => return false,
        };
        let mut buttons = face_buttons(body[0]);
        match &mut self.kit {
            Kit::Rock { model, pending, .. } => {
                // Some Windows drivers omit the shared PS3 product revision.
                // Once a flag is observed, never count a flagless release as RB1.
                let flagged = body[1] & (report::PAD | report::CYMBAL) != 0;
                let protocol = model.unwrap_or(if flagged { Rock::Rb2 } else { Rock::Rb1 });
                let Some(frame) = protocol.decode(body) else {
                    return false;
                };
                if flagged && model.is_none() {
                    *model = Some(protocol);
                }
                observe_cymbals(&mut self.paired, &frame);
                buttons |= frame.navigation;
                if frame.pedals != 0 {
                    buttons |= Button::LeftBumper as u16;
                }
                pending.push(frame, at);
            }
            Kit::Hero { model, pending, .. } => {
                let Some(frame) = model.decode(body) else {
                    return false;
                };
                buttons |= report::direction(body[2]).unwrap_or_default();
                if body[1] & 1 != 0 {
                    buttons |= Button::Select as u16;
                }
                if body[1] & 2 != 0 {
                    buttons |= Button::Start as u16;
                }
                if body[0] & 16 != 0 {
                    buttons |= Button::LeftBumper as u16;
                }
                if body[0] & 32 != 0 {
                    buttons |= Button::Cross as u16;
                }
                pending.push(frame, at);
            }
        }
        self.update_buttons(buttons);
        true
    }

    fn update_buttons(&mut self, buttons: u16) {
        self.pressed |= buttons & !self.held;
        self.held = buttons;
    }

    pub fn poll(&mut self, targets: Targets, playing: bool) -> u16 {
        let buttons = self.held | std::mem::take(&mut self.pressed);
        if !playing {
            // Preserve held contacts but never score a menu gesture after resume.
            match &mut self.kit {
                Kit::Rock {
                    pending, receiver, ..
                } => receiver.sync_menu(pending.take_latest()),
                Kit::Hero {
                    pending, receiver, ..
                } => receiver.sync_menu(pending.take_latest()),
            }
            return buttons;
        }
        let hits = match &mut self.kit {
            Kit::Rock {
                pending, receiver, ..
            } => {
                for (frame, at) in pending.0.drain(..) {
                    receiver.ingest_frame(frame, targets, at);
                }
                receiver.poll(targets)
            }
            Kit::Hero {
                pending, receiver, ..
            } => {
                for (frame, at) in pending.0.drain(..) {
                    receiver.ingest_frame(frame, targets, at);
                }
                receiver.poll(targets)
            }
        };
        hits | (buttons & (Button::Start as u16 | Button::Select as u16))
    }
}

fn observe_cymbals(paired: &mut [bool; 3], frame: &report::Frame) {
    for (lane, color) in paired.iter_mut().zip(&COLORS[1..]) {
        *lane |= frame.cymbals & color != 0;
    }
}

fn face_buttons(colors: u8) -> u16 {
    [
        Button::Square,
        Button::Cross,
        Button::Circle,
        Button::Triangle,
    ]
    .into_iter()
    .enumerate()
    .filter(|(index, _)| colors & (1 << index) != 0)
    .fold(0, |bits, (_, button)| bits | button as u16)
}
