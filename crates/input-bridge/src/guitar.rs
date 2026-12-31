//! Translate instrument reports before the normal per-player menu and role routing.
//! Keep USB layout decisions out of the five-color chart rules.
mod receiver;
#[cfg(test)]
mod tests;

use crate::instrument::GuitarAction;
use input_prompts::controls::Button;
use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

pub(crate) use receiver::Model;
use receiver::Position;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Snapshot {
    pub buttons: u16,
    pub whammy: u8,
}

impl Snapshot {
    pub fn start(self) -> bool {
        self.buttons & Button::Start as u16 != 0
    }
}

#[derive(Default)]
struct ProStrings {
    previous: Option<[u8; 6]>,
    last_down: bool,
}

impl ProStrings {
    // Receivers latch the last pick velocity. A repeated packet is not a pick.
    // Treat a simultaneous chord as one strum. Prime at connection to avoid
    // replaying the previous player's last strike.
    fn strum(&mut self, velocities: [u8; 6]) -> u16 {
        let Some(before) = self.previous.replace(velocities) else {
            return 0;
        };
        if !velocities
            .iter()
            .zip(before)
            .any(|(&next, old)| next != 0 && next != old)
        {
            return 0;
        }
        self.last_down = !self.last_down;
        if self.last_down {
            Button::Down as u16
        } else {
            Button::Up as u16
        }
    }
}

impl Position {
    fn five_color(self, strings: &mut ProStrings) -> Option<(Snapshot, u16)> {
        let mut pick = 0;
        use GuitarAction::{Blue, Green, Orange, Red, Yellow};
        let mut buttons = self.navigation;
        let colors = match self.neck {
            receiver::Neck::Standard(colors) => {
                instrument_layout::Mode::Guitar.five_fret().held(&colors)?
            }
            receiver::Neck::Live { black, white } => instrument_layout::Mode::GuitarLive
                .five_fret()
                .held([black, white].as_flattened())?,
            receiver::Neck::Pro {
                colors,
                velocities,
                frets,
            } => {
                pick = strings.strum(velocities);
                // Some adapters only provide positions. Prefer the instrument's
                // own legacy flags. The first five frets are the fallback bank.
                let legacy = if colors.contains(&true) {
                    colors
                } else {
                    std::array::from_fn(|i| frets.contains(&(i as u8 + 1)))
                };
                instrument_layout::Mode::GuitarPro
                    .five_fret()
                    .held(&legacy)?
            }
        };
        for (held, action) in colors.into_iter().zip([Green, Red, Yellow, Blue, Orange]) {
            if held {
                buttons |= action.button() as u16;
            }
        }
        Some((
            Snapshot {
                buttons,
                whammy: self.whammy,
            },
            pick,
        ))
    }
}

/// One queue per open receiver. A fresh game poll consumes one digital change.
/// Coalesce analog jitter and discard stale transitions after a loading stall.
#[derive(Default)]
pub(crate) struct Player {
    strings: ProStrings,
    pending: VecDeque<(Instant, Snapshot)>,
    latest: Snapshot,
}

impl Player {
    pub fn push(&mut self, model: Model, bytes: &[u8], now: Instant) -> bool {
        let Some(position) = model.decode(bytes) else {
            return false;
        };
        self.push_position(position, now)
    }

    #[cfg(windows)]
    pub fn push_standard(&mut self, colors: [bool; 5], navigation: u16, whammy: u8, now: Instant) {
        self.push_position(
            Position {
                neck: receiver::Neck::Standard(colors),
                navigation,
                whammy,
            },
            now,
        );
    }

    fn push_position(&mut self, position: Position, now: Instant) -> bool {
        // A string pick is a single pulse even when the receiver sends no
        // release. Frets and the physical strum bar remain level-triggered.
        let Some((next, pick)) = position.five_color(&mut self.strings) else {
            return false;
        };
        if self.latest.buttons != next.buttons || pick != 0 {
            if self.pending.len() >= 32 {
                self.pending.clear();
            }
            self.pending.push_back((
                now,
                Snapshot {
                    buttons: next.buttons | pick,
                    ..next
                },
            ));
        } else if let Some((_, state)) = self.pending.back_mut() {
            state.whammy = next.whammy;
        }
        self.latest = next;
        true
    }

    pub fn latest(&self) -> Snapshot {
        self.latest
    }

    pub fn poll(&mut self, now: Instant) -> Snapshot {
        while let Some((time, frame)) = self.pending.pop_front() {
            if now.saturating_duration_since(time) <= Duration::from_millis(100) {
                return frame;
            }
        }
        self.latest
    }
}
