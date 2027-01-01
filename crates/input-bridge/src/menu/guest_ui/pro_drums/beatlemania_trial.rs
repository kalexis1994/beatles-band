//! Windows-only drum trial. A disposable local player responds to the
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

// The native drums can store a simultaneous hit in separate entries.
// Use the chart tick, never a rounded millisecond or a polling interval.
struct Group {
    tick: u32,
    indices: Vec<u32>,
    time_ms: u32,
    hits: Hits,
}

/// Hold only the next group, and publish it only if the whole track validates.
pub(super) struct Window {
    manager: u32,
    now: f32,
    paired: [bool; 3],
    next: Option<Group>,
    judgments: Vec<(u32, bool)>,
}

impl Window {
    pub(super) fn new(manager: u32, now: f32) -> Self {
        Self {
            manager,
            now,
            paired: [true; 3],
            next: None,
            judgments: Vec::new(),
        }
    }

    pub(super) fn with_pairs(mut self, paired: [bool; 3]) -> Self {
        self.paired = paired;
        self
    }

    pub(super) fn observe_judgment(&mut self, index: u32, hit: u8, missed: u8) {
        match (hit, missed) {
            (1, 0) => self.judgments.push((index, true)),
            (0, 1) => self.judgments.push((index, false)),
            _ => {}
        }
    }

    pub(super) fn offer(&mut self, index: u32, delta: f32, mask: u16, chart: &Markers, tick: u32) {
        // Aim for the closest poll at 60 Hz. A 32 ms lead can put a fast
        // repeat closer to the previous contact. Allow one delayed delivery
        // after a hitch only while the native entry remains unresolved.
        if !(-0.085..=0.008).contains(&delta) || mask == 0 || mask > 31 {
            return;
        }
        let group = self.next.get_or_insert_with(|| Group {
            tick,
            indices: Vec::new(),
            time_ms: ((self.now + delta) * 1000.).round() as u32,
            hits: [None; 5],
        });
        if group.tick != tick {
            return;
        }
        group.indices.push(index);
        for (slot, hit) in group.hits.iter_mut().enumerate() {
            if mask & (1 << slot) == 0 {
                continue;
            }
            *hit = Some(match slot {
                0 => DrumSurface::Kick,
                1 => DrumSurface::RedPad,
                _ => {
                    DrumSurface::PAIRED[slot - 2]
                        [usize::from(self.paired[slot - 2] && !chart.tom(slot - 2, tick))]
                }
            });
        }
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
    kit: Option<crate::midi_input::trial_kit::Kit>,
    verified: bool,
    coverage: super::drum_coverage::Coverage,
    previous: Option<(bool, u8, u8)>,
    reported_seconds: f32,
    now: f32,
}

impl Trial {
    pub(super) fn begin_poll(&mut self) {
        self.pending = [None; 5];
        self.verified = false;
    }

    pub(super) fn press(
        &mut self,
        targets: Targets,
        receiver: Option<&mut crate::rock_band_drums::Kit>,
    ) -> u16 {
        if !self.verified {
            self.kit = None;
            return 0;
        }
        let hits = std::mem::take(&mut self.pending);
        let buttons = if let Some(kit) = receiver {
            kit.play(hits.into_iter().flatten(), targets)
        } else {
            self.kit.get_or_insert_with(Default::default).poll(
                hits.into_iter().flatten(),
                targets,
                std::time::Instant::now(),
            )
        };
        self.coverage.delivery(&hits, buttons);
        buttons
    }

    pub(super) fn finish(&mut self) {
        if self.manager != 0 {
            if let Some(line) = self.coverage.summary() {
                report(line);
            }
            *self = Default::default();
        }
    }

    fn schedule(&mut self, window: Window, meter: Meter, fill: Option<usize>) {
        let Window {
            manager,
            now,
            next,
            judgments,
            ..
        } = window;
        if self.manager != manager || now + 0.4 < self.now {
            *self = Self {
                manager,
                ..Default::default()
            };
        }
        self.now = now;
        self.verified = true;
        for (index, hit) in judgments {
            if self.coverage.new_miss(index, hit) {
                report(format!(
                    "drum-miss ms={:.0} {}",
                    now * 1000.,
                    self.coverage.timing(index)
                ));
            }
        }
        if let Some(group) = next
            && let Some(&last_index) = group.indices.last()
            && self.last.is_none_or(|last| last_index > last)
        {
            self.coverage.group(group.time_ms, &group.hits);
            self.pending = group.hits;
            self.coverage.submitted(
                &group.indices,
                (now * 1000. - group.time_ms as f32).round() as i32,
            );
            self.last = Some(last_index);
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
        if self.manager == 0 {
            report("drum-coverage-start".into());
        }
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
    fn wait_for_the_nearest_poll_and_bound_late_recovery() {
        let chart = Markers::default();
        for (delta, offered) in [
            (0.032, false),
            (0.008, true),
            (-0.060, true),
            (-0.085, true),
            (-0.090, false),
        ] {
            let mut window = Window::new(1, 1.);
            window.offer(2, delta, 2, &chart, 500);
            assert_eq!(window.next.is_some(), offered);
        }
    }

    #[test]
    fn merge_all_contacts_on_the_same_tick_even_across_native_entries() {
        let chart = Markers::default();
        let mut trial = Trial::default();
        let mut window = Window::new(1, 0.5);
        window.offer(1, 0., 1, &chart, 480);
        window.offer(2, 0., 2, &chart, 480);
        window.offer(3, 0., 4, &chart, 480);
        window.offer(4, 0.0004, 8, &chart, 481);
        trial.schedule(window, READY, None);
        assert_eq!(
            trial.pending,
            [
                Some(DrumSurface::Kick),
                Some(DrumSurface::RedPad),
                Some(DrumSurface::YellowCymbal),
                None,
                None
            ]
        );
        assert_eq!(trial.last, Some(3));
        trial.begin_poll();
        let mut repeated = Window::new(1, 0.51);
        repeated.offer(3, -0.01, 4, &chart, 480);
        trial.schedule(repeated, READY, None);
        assert_eq!(trial.pending, [None; 5]);
    }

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
