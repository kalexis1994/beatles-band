//! A diagnostic button sweep independent of song content. The guest clock
//! only determines when to advance. The guest owns judgment and scoring.
pub(crate) mod effects;
use super::{Model, Receiver};
use input_prompts::controls::Button;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Instant;

const OFF: u32 = u32::MAX;
const WAITING: u32 = OFF - 1;
const STEP_MS: u32 = 180;
// The game clock is published by the note watcher. The primary receiver
// consumes only its latest value on the input thread.
static CLOCK: AtomicU32 = AtomicU32::new(OFF);

pub(crate) fn screen(name: &[u8]) {
    if name == b"game_screen"
        && std::env::var_os("BAND_GUITAR_TRIAL").as_deref() == Some("1".as_ref())
        && std::env::var_os("BAND_USER_ROOT").is_some_and(|root| !root.is_empty())
    {
        let _ = CLOCK.compare_exchange(OFF, WAITING, Ordering::Relaxed, Ordering::Relaxed);
    } else {
        CLOCK.store(OFF, Ordering::Relaxed);
    }
}

pub(crate) fn tick(ms: f64) {
    advance(&CLOCK, ms);
}

fn advance(clock: &AtomicU32, ms: f64) {
    if (0.0..f64::from(WAITING)).contains(&ms) {
        let _ = clock.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |old| {
            (old != OFF && (old == WAITING || old < ms as u32)).then_some(ms as u32)
        });
    }
}

#[derive(Default)]
pub(super) struct Trial {
    last: Option<Stroke>,
    received: u32,
    sent: u32,
    strumming: bool,
    effects: effects::Gesture,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Stroke {
    fret: u8,
    pick: Option<u8>,
}

pub(crate) fn running_time_ms() -> Option<u32> {
    let ms = CLOCK.load(Ordering::Relaxed);
    (ms != OFF).then_some(ms)
}

pub(in crate::gamepads) fn sweep(ms: u32) -> Option<(usize, Option<usize>)> {
    if ms >= WAITING || ms % STEP_MS >= 140 {
        return None;
    }
    let step = (ms / STEP_MS) as usize;
    let color = [0, 1, 2, 3, 4, 2, 1, 0, 2, 1][step % 10];
    Some((color, (40..100).contains(&(ms % STEP_MS)).then_some(step)))
}

fn stroke(model: Model, ms: u32) -> Option<Stroke> {
    let (color, pick) = sweep(ms)?;
    let fret = match model {
        Model::Live => {
            super::LAYOUTS[0].live[instrument_layout::Mode::GuitarLive.five_fret().buttons()[color]]
        }
        _ => b"12345"[color],
    };
    let pick = pick.map(|step| match model {
        Model::Squier | Model::Mustang => b"QWERTY"[step % 6],
        _ => [40, 38][step % 2],
    });
    Some(Stroke { fret, pick })
}

impl Receiver {
    pub(super) fn drive(&mut self, now: Instant) {
        self.drive_at(now, CLOCK.load(Ordering::Relaxed));
    }

    fn drive_at(&mut self, now: Instant, ms: u32) {
        if let Some(test) = effects::selected()
            && ms < WAITING
        {
            self.play_gesture(test, ms, now);
            // Avoid random overstrum samples in paired output measurements.
            if test.measures_mix() {
                return;
            }
        }
        let next = stroke(self.model, ms);
        let before = self.trial.last;
        if ms == OFF && (before.is_some() || self.trial.sent != 0) {
            crate::benchmark::report(format!(
                "guitar-end model={:?} sent={} received={}",
                self.model, self.trial.sent, self.trial.received
            ));
            self.clear();
            return;
        }
        if before == next {
            return;
        }
        self.trial.last = next;
        if let Some(old) = before {
            if let Some(key) = old.pick {
                self.key(key.into(), false, now);
            }
            if next.is_none_or(|new| new.fret != old.fret) {
                self.key(old.fret.into(), false, now);
            }
        }
        if let Some(new) = next {
            if before.is_none_or(|old| new.fret != old.fret) {
                self.key(new.fret.into(), true, now);
            }
            if let Some(key) = new.pick {
                self.key(key.into(), true, now);
                self.trial.sent += 1;
            }
        }
    }
}

impl Trial {
    pub(super) fn observe(&mut self, buttons: u16) {
        if self.sent == 0 {
            return;
        }
        let active = buttons & (Button::Up as u16 | Button::Down as u16) != 0;
        if active && !self.strumming {
            self.received += 1;
            if self.received == 1 || self.received.is_multiple_of(100) {
                crate::benchmark::report(format!(
                    "guitar-strums sent={} received={}",
                    self.sent, self.received
                ));
            }
        }
        self.strumming = active;
    }
}

#[cfg(test)]
mod tests;
