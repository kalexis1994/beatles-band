//! Per-present intervals from the native frame profiler. The rhythm sample
//! is the last reported song clock, not an exact timestamp for the draw.
use serde::{Deserialize, Serialize};

#[derive(Default, Serialize, Deserialize, Debug)]
pub struct Peak {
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
pub struct Metrics {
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
            self.frames += 1;
            self.pipeline_misses += peak.misses;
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

    pub fn finish(&mut self) {
        let total = self.intervals.iter().sum::<f64>();
        if total <= 0. {
            return;
        }
        self.fps = self.frames as f64 * 1000. / total;
        self.intervals.sort_by(f64::total_cmp);
        self.p95_ms = self.intervals[(95 * self.frames).div_ceil(100) - 1];
        self.p99_ms = self.intervals[(99 * self.frames).div_ceil(100) - 1];
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
