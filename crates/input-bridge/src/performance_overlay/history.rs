//! Intervals between successful DXGI presentations, including stalls.
use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};
pub(super) const WINDOW: usize = 120;
pub(super) const BUDGET_MS: f32 = 1000.0 / 60.0;

#[derive(Clone, Copy, Default)]
pub(super) struct Frame {
    pub ms: f32,
    pub wait_ms: f32,
    pub draws: u32,
}

#[derive(Default)]
pub(super) struct History {
    last: Option<Instant>,
    samples: VecDeque<Frame>,
}

pub(super) struct Summary {
    pub fps: f32,
    pub low: f32,
    pub peak: f32,
    pub average: Frame,
    pub times: Vec<f32>,
}

impl History {
    pub fn present(&mut self, now: Instant, wait_ms: f32, draws: u32) {
        let Some(previous) = self.last.replace(now) else {
            return;
        };
        let elapsed = now.saturating_duration_since(previous);
        if elapsed == Duration::ZERO {
            return;
        }
        if self.samples.len() == WINDOW {
            self.samples.pop_front();
        }
        self.samples.push_back(Frame {
            ms: elapsed.as_secs_f32() * 1000.,
            wait_ms,
            draws,
        });
    }

    pub fn summary(&self) -> Option<Summary> {
        let times: Vec<_> = self.samples.iter().map(|f| f.ms).collect();
        let mut sorted = times.clone();
        sorted.sort_unstable_by(f32::total_cmp);
        let peak = *sorted.last()?;
        let p99 = sorted[(times.len() * 99).div_ceil(100) - 1];
        let mut average = Frame::default();
        let mut count = 0.;
        for frame in self.samples.iter().rev().take(60) {
            count += 1.;
            average.ms += frame.ms;
            average.draws = average.draws.saturating_add(frame.draws);
            average.wait_ms += frame.wait_ms;
        }
        average.ms /= count;
        average.wait_ms /= count;
        average.draws /= count as u32;
        Some(Summary {
            fps: 1000. / average.ms,
            low: 1000. / p99,
            peak,
            average,
            times,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn real_intervals_keep_hitches_and_expire_in_order() {
        let mut history = History::default();
        let mut now = Instant::now();
        history.present(now, 0., 0);
        assert!(history.summary().is_none());
        for ms in [80, 50].into_iter().chain([20; 118]) {
            now += Duration::from_millis(ms);
            history.present(now, 2., 120);
        }
        let s = history.summary().unwrap();
        assert_eq!((s.fps, s.low, s.peak), (50., 20., 80.));
        assert_eq!((s.average.draws, s.average.wait_ms), (120, 2.));
        history.present(now + Duration::from_millis(20), 2., 120);
        let s = history.summary().unwrap();
        assert_eq!((s.low, s.peak, s.times.len()), (50., 50., 120));
    }
}
