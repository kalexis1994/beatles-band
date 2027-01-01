//! Windows-only visual test. A disposable local player responds to the
//! current GemManager window. Never modify energy, judgments or score.
use super::{DrumSurface, Head, Memory, Targets, markers::Markers, scalar, widgets::Finish, word};
use crate::benchmark::report;
use std::sync::LazyLock;

pub(super) fn enabled() -> bool {
    static ENABLED: LazyLock<bool> = LazyLock::new(|| {
        super::trial() && std::env::var("BAND_DRUM_BEATLEMANIA").as_deref() == Ok("1")
    });
    *ENABLED
}

fn deployment_start_seconds() -> f32 {
    static START_MS: LazyLock<u32> = LazyLock::new(|| {
        std::env::var("BAND_DRUM_DEPLOY_AFTER_MS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(0)
    });
    *START_MS as f32 / 1000.
}

type Hits = [Option<DrumSurface>; 5];

/// Hold only the next group, and publish it only if the whole track validates.
pub(super) struct Window {
    manager: u32,
    now: f32,
    next: Option<(u32, Hits)>,
}

impl Window {
    pub(super) fn new(manager: u32, now: f32) -> Self {
        Self {
            manager,
            now,
            next: None,
        }
    }

    pub(super) fn offer(&mut self, index: u32, delta: f32, mask: u16, chart: &Markers, tick: u32) {
        if self.next.is_some() || !(-0.045..=0.032).contains(&delta) {
            return;
        }
        let hits = std::array::from_fn(|slot| {
            if mask & (1 << slot) == 0 {
                return None;
            }
            Some(match slot {
                0 => DrumSurface::Kick,
                1 => DrumSurface::RedPad,
                _ => DrumSurface::PAIRED[slot - 2][usize::from(!chart.tom(slot - 2, tick))],
            })
        });
        self.next = Some((index, hits));
    }
}

#[derive(Clone, Copy)]
struct Meter {
    energy: f32,
    active: bool,
}

impl Meter {
    fn read(memory: &Memory<'_>, user: u32) -> Option<Self> {
        let player = u32::from_be_bytes(memory.read(user.checked_add(0x12c)?)?);
        let bytes = memory.read::<0x10d>(player)?;
        let energy = scalar(&bytes, 0x108)?;
        if word(&bytes, 0)? != 0xab5954
            || word(&bytes, 0xc0)? != user.checked_add(4)?
            || bytes[0x10c] > 1
            || !(0.0..=1.0).contains(&energy)
        {
            return None;
        }
        let active = bytes[0x10c] == 1;

        Some(Self { energy, active })
    }
}

#[derive(Default)]
pub(super) struct Trial {
    manager: u32,
    last: Option<u32>,
    fill: Option<usize>,
    pending: Hits,
    previous: Option<(bool, u8, u8)>,
    reported_seconds: f32,
    now: f32,
}

impl Trial {
    pub(super) fn begin_poll(&mut self) {
        self.pending = [None; 5];
    }

    pub(super) fn press(&mut self, targets: Targets) -> u16 {
        std::mem::take(&mut self.pending)
            .into_iter()
            .flatten()
            .fold(0, |bits, surface| {
                bits | crate::midi_input::trial_hit(surface, targets)
            })
    }

    fn schedule(&mut self, window: Window, meter: Meter, fill: Option<usize>) {
        let Window { manager, now, next } = window;
        if self.manager != manager || now + 0.4 < self.now {
            *self = Self {
                manager,
                ..Default::default()
            };
        }
        self.now = now;
        if let Some((index, hits)) = next
            && self.last.is_none_or(|last| index > last)
        {
            self.pending = hits;
            self.last = Some(index);
        }
        if let Some(index) = fill
            && self.fill != Some(index)
        {
            self.fill = Some(index);
            if meter.energy >= 0.5 && !meter.active {
                self.pending[4].get_or_insert(DrumSurface::GreenCymbal);
            }
        }
    }

    pub(super) fn observe(
        &mut self,
        memory: &Memory<'_>,
        user: u32,
        window: Window,
        heads: &[Head],
        chart: &Markers,
    ) {
        let Some(meter) = Meter::read(memory, user) else {
            return;
        };
        let Meter { energy, active } = meter;
        let now = window.now;
        let fill = chart
            .fills
            .due(now)
            .filter(|_| now >= deployment_start_seconds());
        self.schedule(window, meter, fill);
        let (phrase, surfaces) = visible_surfaces(heads);
        let status = (active, phrase, surfaces);
        if self.previous != Some(status) || now - self.reported_seconds >= 1. {
            report(format!(
                "drum-fx ms={:.0} energy={energy:.3} active={active} phrase={phrase} surfaces={surfaces}",
                now * 1000.
            ));
            self.previous = Some(status);
            self.reported_seconds = now;
        }
    }
}

fn visible_surfaces(heads: &[Head]) -> (u8, u8) {
    let mut phrase = 0;
    let mut surfaces = 0;
    for head in heads.iter().filter(|h| h.opacity > 128) {
        let kind = if head.cymbal {
            1
        } else if head.pad > 0 {
            2
        } else {
            4
        };
        surfaces |= kind;
        if head.widget.finish == Finish::Phrase {
            phrase |= kind;
        }
    }

    (phrase, surfaces)
}

#[cfg(test)]
mod tests {
    use super::*;

    const READY: Meter = Meter {
        energy: 0.5,
        active: false,
    };

    #[test]
    fn one_crash_per_window_preserves_other_strikes_and_resets_on_restart() {
        let mut trial = Trial::default();
        let mut window = Window::new(100, 10.);
        window.offer(1, 0., 0b00101, &Markers::default(), 0);
        trial.schedule(window, READY, Some(1));
        assert_eq!(
            trial.pending,
            [
                Some(DrumSurface::Kick),
                None,
                Some(DrumSurface::YellowCymbal),
                None,
                Some(DrumSurface::GreenCymbal)
            ]
        );
        trial.begin_poll();
        trial.schedule(Window::new(100, 10.01), READY, Some(1));
        assert_eq!(trial.pending, [None; 5]);
        trial.schedule(Window::new(100, 1.), READY, Some(1));
        assert_eq!(trial.pending[4], Some(DrumSurface::GreenCymbal));
    }

    #[test]
    fn low_energy_or_deploying_player_keeps_pad_and_has_no_extra_crash() {
        for meter in [
            Meter {
                energy: 0.49,
                ..READY
            },
            Meter {
                active: true,
                ..READY
            },
        ] {
            let mut trial = Trial::default();
            let mut window = Window::new(2, 1.);
            window.offer(5, 0.1, 4, &Markers::default(), 0);
            window.offer(6, 0., 2, &Markers::default(), 0);
            trial.schedule(window, meter, Some(1));
            assert_eq!(
                trial.pending,
                [None, Some(DrumSurface::RedPad), None, None, None]
            );
            trial.begin_poll();
            trial.schedule(Window::new(2, 1.1), READY, None);
            assert_eq!(trial.pending, [None; 5]);
        }
    }
}
