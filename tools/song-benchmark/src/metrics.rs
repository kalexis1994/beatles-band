//! Per-present intervals from the native frame profiler. The rhythm sample
//! is the last reported song clock, not an exact timestamp for the draw.
use serde::{Deserialize, Serialize};

#[derive(Clone, Default, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct Peak {
    /// Monotonic timestamp for correlation with an external CPU trace.
    pub host_seconds: Option<f64>,
    pub shader_compiles: u64,
    pub disk_hits: u64,
    pub upload_bytes: u64,
    pub full_passes: u64,
    pub slot_ms: f64,
    pub acquire_ms: f64,
    pub frame: u64,
    pub last_note_ms: f64,
    pub interval_ms: f64,
    pub draws: u64,
    pub misses: u64,
    pub shader_ms: f64,
    pub create_pso_ms: f64,
    pub fence_ms: f64,
    pub geometry_ms: f64,
    pub present_ms: f64,
    pub translation_ms: f64,
    pub texture_ms: f64,
    pub decodes: u64,
}

fn number(fields: &[&str], key: &str) -> Option<f64> {
    let value = fields
        .iter()
        .find_map(|s| s.strip_prefix(key))?
        .parse::<f64>()
        .ok()?;
    value.is_finite().then_some(value)
}

impl Peak {
    fn parse(line: &str, note: f64) -> Option<Self> {
        let parts: Vec<_> = line.split_ascii_whitespace().collect();
        if parts.len() != 14 {
            return None;
        }
        let ms = |index: usize| {
            let n = parts[index].parse::<f64>().ok()?;
            (n.is_finite() && n >= 0.).then_some(n)
        };
        Some(Self {
            frame: parts[0].parse().ok()?,
            last_note_ms: note,
            interval_ms: ms(1)?,
            draws: parts[2].parse().ok()?,
            misses: parts[4].parse().ok()?,
            shader_ms: ms(5)?,
            create_pso_ms: ms(6)?,
            fence_ms: ms(7)?,
            geometry_ms: ms(9)?,
            present_ms: ms(11)?,
            translation_ms: ms(12)?,
            ..Self::default()
        })
    }
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Metrics {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub drums: Option<crate::drum_trial::Drums>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub guitar: Option<crate::guitar_trial::Strums>,
    #[serde(skip)]
    vulkan: crate::vulkan::Trace,
    pub vulkan_descriptors: Option<crate::vulkan::reuse::Reuse>,
    pub vulkan_mesh_bytes: Option<crate::vulkan::reuse::Reuse>,
    pub vulkan_pacing: Option<crate::vulkan::pacing::Pacing>,
    pub full_passes: u64,
    pub upload_bytes: u64,
    pub p999_ms: f64,
    pub over_33_ms: usize,
    pub over_250_ms: usize,
    pub elapsed_ms: f64,
    pub translation_ms: f64,
    pub creation_ms: f64,
    pub upload_ms: f64,
    pub blocked_ms: f64,
    #[serde(default)]
    pub renderer: crate::renderer::Renderer,
    pub song: String,
    pub last_note_ms: f64,
    pub frames: usize,
    pub invalid_samples: usize,
    pub fps: f64,
    pub p95_ms: f64,
    pub p99_ms: f64,
    pub over_budget: usize,
    pub over_50_ms: usize,
    pub over_100_ms: usize,
    pub shader_compiles: usize,
    pub pipeline_misses: u64,
    pub max_clock_drift_ms: f64,
    pub clock_samples: usize,
    pub stationary_note_samples: usize,
    pub max_clock_step_loss_ms: f64,
    pub worst_clock_note_ms: f64,
    #[serde(skip)]
    previous_mix_ms: Option<f64>,
    pub peaks: Vec<Peak>,
    #[serde(skip)]
    intervals: Vec<f64>,
    #[serde(skip)]
    clock_offset: Option<f64>,
}

impl Metrics {
    pub fn sample(&mut self, line: &str) {
        if let Some(value) = line.strip_prefix("[rhythm] ") {
            let fields: Vec<_> = value.split_whitespace().collect();
            if let (Some(note), Some(mix)) =
                (number(&fields, "note_ms="), number(&fields, "mix_ms="))
                && note > 0.
            {
                // A cumulative offset can hide a pause followed by a catch-up.
                // Keep the worst individual observation as well. This measures
                // watcher progress, not the audio heard at the output device.
                if let Some(previous) = self.previous_mix_ms
                    && mix > previous
                    && note >= self.last_note_ms
                {
                    self.stationary_note_samples += usize::from(note == self.last_note_ms);
                    let loss = (mix - previous) - (note - self.last_note_ms);
                    if loss > self.max_clock_step_loss_ms {
                        self.max_clock_step_loss_ms = loss;
                        self.worst_clock_note_ms = self.last_note_ms;
                    }
                }
                self.clock_samples += 1;
                self.previous_mix_ms = Some(mix);
                let offset = mix - note;
                let initial = *self.clock_offset.get_or_insert(offset);
                self.max_clock_drift_ms = self.max_clock_drift_ms.max((initial - offset).abs());
                self.last_note_ms = note;
            }
        } else if let Some(value) = line.strip_prefix("[pipelines] live_shader_compiles=") {
            self.shader_compiles += value.trim().parse::<usize>().unwrap_or_default();
        } else if let Some(value) = line.strip_prefix("[band-frame] ") {
            let Some(peak) = Peak::parse(value, self.last_note_ms) else {
                self.invalid_samples += 1;
                return;
            };
            self.record(peak);
        } else if let Some(value) = line.strip_prefix("[RSX vulkan] material descriptors: ") {
            self.vulkan_descriptors = self.vulkan.descriptors.observe(value, " requests");
        } else if let Some(value) = line.strip_prefix("[RSX vulkan] resident vertices: ") {
            self.vulkan_mesh_bytes = self.vulkan.mesh_bytes.observe(value, " bytes");
        } else if let Some(value) = line.strip_prefix("[vk-work] ") {
            self.invalid_samples += usize::from(!self.vulkan.work(value));
        } else if let Some(value) = line.strip_prefix("[vk-present] ") {
            match self.vulkan.present(value, &self.song) {
                None => self.invalid_samples += 1,
                Some(None) => {}
                Some(Some(mut peak)) => {
                    peak.frame = self.frames as u64 + 1;
                    peak.last_note_ms = self.last_note_ms;
                    self.vulkan_pacing.get_or_insert_default().observe(&peak);
                    self.record(peak);
                }
            }
        } else if let Some(value) = line.strip_prefix("[band-slow-frame] ") {
            let fields: Vec<_> = value.split_whitespace().collect();
            if let Some(frame) = number(&fields, "frame=")
                && let Some(peak) = self.peaks.iter_mut().find(|p| p.frame == frame as u64)
            {
                peak.texture_ms = number(&fields, "texture_ms=").unwrap_or_default();
                peak.decodes = number(&fields, "decodes=").unwrap_or_default() as u64;
            }
        }
    }

    fn record(&mut self, peak: Peak) {
        self.shader_compiles = self
            .shader_compiles
            .saturating_add(peak.shader_compiles as usize);
        self.full_passes = self.full_passes.saturating_add(peak.full_passes);
        self.upload_bytes = self.upload_bytes.saturating_add(peak.upload_bytes);
        self.over_33_ms += usize::from(peak.interval_ms > 1000. / 30.);
        self.over_250_ms += usize::from(peak.interval_ms > 250.);
        self.translation_ms += peak.translation_ms;
        self.creation_ms += peak.create_pso_ms;
        self.upload_ms += peak.texture_ms;
        self.blocked_ms += peak.fence_ms;
        self.frames += 1;
        self.pipeline_misses = self.pipeline_misses.saturating_add(peak.misses);
        self.intervals.push(peak.interval_ms);
        self.over_budget += usize::from(peak.interval_ms > 1000. / 60.);
        self.over_50_ms += usize::from(peak.interval_ms > 50.);
        self.over_100_ms += usize::from(peak.interval_ms > 100.);
        if self.peaks.len() < 20
            || self
                .peaks
                .last()
                .is_some_and(|p| p.interval_ms < peak.interval_ms)
        {
            self.peaks.push(peak);
            self.peaks
                .sort_by(|a, b| b.interval_ms.total_cmp(&a.interval_ms));
            self.peaks.truncate(20);
        }
    }

    pub fn finish(&mut self) {
        let total = self.intervals.iter().sum::<f64>();
        if total <= 0. {
            return;
        }
        self.elapsed_ms = total;
        self.fps = self.frames as f64 * 1000. / total;
        self.intervals.sort_by(f64::total_cmp);
        self.p95_ms = self.intervals[(95 * self.frames).div_ceil(100) - 1];
        self.p99_ms = self.intervals[(99 * self.frames).div_ceil(100) - 1];
        self.p999_ms = self.intervals[(999 * self.frames).div_ceil(1000) - 1];
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_catch_up_does_not_erase_the_previous_clock_stop() {
        let mut m = Metrics::default();
        m.sample("[rhythm] mix_ms=8000 note_ms=3000");
        m.sample("[rhythm] mix_ms=9000 note_ms=3000");
        m.sample("[rhythm] mix_ms=10000 note_ms=5000");
        assert_eq!(m.stationary_note_samples, 1);
        assert_eq!(m.max_clock_step_loss_ms, 1000.);
        assert_eq!(m.worst_clock_note_ms, 3000.);
        assert_eq!(m.clock_samples, 3);
    }

    #[test]
    fn correlates_spikes_with_the_correct_frame_and_clock() {
        let mut m = Metrics::default();
        m.sample("[rhythm] mix_ms=19000 note_ms=15000");
        m.sample("[band-frame] 4 900 120 5 49 30 600 0 820 3 1 2 5 3000");
        m.sample("[band-frame] 5 10 140 5 0 0 0 0 9 2 1 2 0 3000");
        m.sample("[band-slow-frame] frame=4 texture_ms=3 decodes=72");
        m.sample("[band-frame] 6 NaN");
        m.sample("[rhythm] mix_ms=20000 note_ms=15995");
        m.finish();
        assert_eq!((m.frames, m.invalid_samples, m.over_100_ms), (2, 1, 1));
        assert_eq!(m.peaks[0].decodes, 72);
        assert_eq!(m.peaks[0].create_pso_ms, 600.);
        assert_eq!((m.peaks[0].present_ms, m.peaks[0].translation_ms), (2., 5.));
        assert_eq!(m.peaks[0].last_note_ms, 15000.);
        assert_eq!(m.max_clock_drift_ms, 5.);
        assert_eq!(m.p99_ms, 900.);
    }
}
