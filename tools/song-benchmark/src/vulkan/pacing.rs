//! Classify every late interval before the global top twenty is truncated.
//! Co-occurrence alone cannot establish the cause of a missed deadline.
use crate::metrics::Peak;
use serde::{Deserialize, Serialize};

#[derive(Default, Serialize, Deserialize)]
pub struct DrawBand {
    pub frames: usize,
    pub late: usize,
    pub elapsed_ms: f64,
}

#[derive(Default, Serialize, Deserialize)]
pub struct Pacing {
    /// Hundreds of draws per presentation. The final bucket includes 500+.
    #[serde(default)]
    pub by_draw_count: [DrawBand; 6],
    /// Includes on-time frames and waits overlapping program preparation.
    /// None identifies reports written before this measurement was available.
    pub fence_frames_at_least_1_ms: Option<usize>,
    pub program_work: usize,
    pub upload_or_wait: usize,
    pub other: usize,
    pub other_over_33_ms: usize,
    pub other_peaks: Vec<Peak>,
}

impl Pacing {
    pub fn observe(&mut self, peak: &Peak) {
        *self.fence_frames_at_least_1_ms.get_or_insert(0) += usize::from(peak.fence_ms >= 1.);
        let late = peak.interval_ms > 1000. / 60.;
        if peak.shader_compiles > 0
            || peak.disk_hits > 0
            || peak.misses > 0
            || peak.translation_ms > 0.
            || peak.create_pso_ms > 0.
        {
            self.program_work += usize::from(late);
            return;
        }
        // Some waits overlap uploads. Avoid adding their wall times together.
        if [
            peak.texture_ms,
            peak.fence_ms,
            peak.slot_ms,
            peak.acquire_ms,
            peak.present_ms,
        ]
        .into_iter()
        .any(|ms| ms >= 1.)
        {
            self.upload_or_wait += usize::from(late);
            return;
        }
        // Include on-time intervals to give each workload its own denominator.
        let bucket = (peak.draws / 100).min(5) as usize;
        let band = &mut self.by_draw_count[bucket];
        band.frames += 1;
        band.elapsed_ms += peak.interval_ms;
        if !late {
            return;
        }
        band.late += 1;
        self.other += 1;
        self.other_over_33_ms += usize::from(peak.interval_ms > 1000. / 30.);
        let position = self
            .other_peaks
            .partition_point(|p| p.interval_ms >= peak.interval_ms);
        if position < 20 {
            self.other_peaks.insert(position, peak.clone());
            self.other_peaks.truncate(20);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_fence_intervals_independently_of_frame_deadlines_and_compilation() {
        let mut pacing = Pacing::default();
        for (interval_ms, fence_ms) in [(12., 1.), (25., 3.5), (20., 0.99)] {
            pacing.observe(&Peak {
                interval_ms,
                fence_ms,
                misses: 1,
                ..Peak::default()
            });
        }
        assert_eq!(pacing.fence_frames_at_least_1_ms, Some(2));
        assert_eq!(pacing.program_work, 2);
        assert_eq!(pacing.upload_or_wait, 0);
    }

    #[test]
    fn late_groups_are_exclusive_even_when_work_overlaps() {
        let mut pacing = Pacing::default();
        let mut peak = Peak {
            interval_ms: 1000. / 60.,
            ..Peak::default()
        };
        pacing.observe(&peak);
        peak.interval_ms = 1000. / 30.;
        peak.acquire_ms = 0.9;
        peak.slot_ms = 0.9;
        pacing.observe(&peak);
        peak.present_ms = 1.;
        pacing.observe(&peak);
        peak.disk_hits = 1;
        pacing.observe(&peak);
        assert_eq!(
            (pacing.program_work, pacing.upload_or_wait, pacing.other),
            (1, 1, 1)
        );
        assert_eq!(pacing.other_over_33_ms, 0);
    }

    #[test]
    fn compares_similar_draw_loads_without_compiler_or_wait_intervals() {
        let mut pacing = Pacing::default();
        for (draws, interval_ms) in [
            (99, 10.),
            (100, 20.),
            (199, 12.),
            (500, 18.),
            (u64::MAX, 22.),
        ] {
            pacing.observe(&Peak {
                draws,
                interval_ms,
                ..Peak::default()
            });
        }
        pacing.observe(&Peak {
            draws: 101,
            translation_ms: 2.,
            interval_ms: 20.,
            ..Peak::default()
        });
        pacing.observe(&Peak {
            draws: 101,
            slot_ms: 3.,
            interval_ms: 13.,
            ..Peak::default()
        });
        let bands = &pacing.by_draw_count;
        assert_eq!((bands[0].frames, bands[0].late), (1, 0));
        assert_eq!(
            (bands[1].frames, bands[1].late, bands[1].elapsed_ms),
            (2, 1, 32.)
        );
        assert_eq!((bands[5].frames, bands[5].late), (2, 2));
        assert_eq!((pacing.program_work, pacing.upload_or_wait), (1, 0));
    }

    #[test]
    fn preserves_smaller_spikes_even_after_many_compiles() {
        let mut pacing = Pacing::default();
        for frame in 1..=32 {
            let interval_ms = 40. + frame as f64;
            pacing.observe(&Peak {
                frame,
                interval_ms,
                ..Peak::default()
            });
            pacing.observe(&Peak {
                misses: 1,
                interval_ms: 300.,
                ..Peak::default()
            });
        }
        assert_eq!(pacing.other_peaks.len(), 20);
        assert_eq!(pacing.other_peaks[0].frame, 32);
        assert_eq!(pacing.other_peaks[19].frame, 13);
        assert_eq!((pacing.other_over_33_ms, pacing.program_work), (32, 32));
    }
}
