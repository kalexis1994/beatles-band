//! Native work counters are cumulative. Pair them with the matching accepted
//! presentation before subtracting the previous sample, even across log noise.
pub mod pacing;
pub mod reuse;
use crate::metrics::Peak;

#[derive(Default)]
pub struct Trace {
    pub descriptors: reuse::Samples,
    pub mesh_bytes: reuse::Samples,
    pending: Option<Work>,
    previous: Option<Work>,
}

struct Work {
    host: f64,
    shaders: u64,
    hits: u64,
    translation: f64,
    pipelines: u64,
    creation: f64,
    bytes: u64,
    upload: f64,
    draws: u64,
    blocked: f64,
    full: u64,
}

fn seconds(token: &str) -> Option<f64> {
    let n = token.parse::<f64>().ok()?;
    (n.is_finite() && (0.0..1e12).contains(&n)).then_some(n)
}

impl Work {
    fn parse(line: &str) -> Option<Self> {
        let fields: Vec<_> = line.split_whitespace().collect();
        if fields.len() != 13 {
            return None;
        }
        Some(Self {
            host: seconds(fields[0])?,
            shaders: fields[1].parse().ok()?,
            hits: fields[2].parse().ok()?,
            translation: seconds(fields[3])?,
            pipelines: fields[4].parse().ok()?,
            creation: seconds(fields[5])?,
            bytes: fields[6].parse().ok()?,
            upload: seconds(fields[7])?,
            draws: fields[8].parse().ok()?,
            blocked: 0.,
            full: 0,
        })
    }
}

impl Trace {
    pub fn work(&mut self, line: &str) -> bool {
        let clean = self.pending.is_none();
        self.pending = Work::parse(line);
        if !clean || self.pending.is_none() {
            self.previous = None;
            return false;
        }
        true
    }

    /// None means a broken record. The first complete pair is only a baseline.
    pub fn present(&mut self, line: &str, song: &str) -> Option<Option<Peak>> {
        let previous = self.previous.take();
        let mut now = self.pending.take()?;
        let fields: Vec<_> = line.split_whitespace().collect();
        if fields.len() != 10
            || seconds(fields[0])? != now.host
            || !matches!(fields[2], "outside" | "unavailable") && fields[2] != song
        {
            return None;
        }
        now.blocked = seconds(fields[1])?;
        now.full = fields[3].parse().ok()?;
        let slot_ms = seconds(fields[7])? * 1000.;
        let acquire_ms = seconds(fields[8])? * 1000.;
        let present_ms = seconds(fields[9])? * 1000.;
        let Some(old) = previous else {
            self.previous = Some(now);
            return Some(None);
        };
        if now.host <= old.host
            || now.translation < old.translation
            || now.creation < old.creation
            || now.upload < old.upload
            || now.blocked < old.blocked
        {
            return None;
        }
        let sample = Peak {
            host_seconds: Some(now.host),
            interval_ms: (now.host - old.host) * 1000.,
            draws: now.draws.checked_sub(old.draws)?,
            shader_compiles: now.shaders.checked_sub(old.shaders)?,
            disk_hits: now.hits.checked_sub(old.hits)?,
            misses: now.pipelines.checked_sub(old.pipelines)?,
            translation_ms: (now.translation - old.translation) * 1000.,
            create_pso_ms: (now.creation - old.creation) * 1000.,
            upload_bytes: now.bytes.checked_sub(old.bytes)?,
            texture_ms: (now.upload - old.upload) * 1000.,
            fence_ms: (now.blocked - old.blocked) * 1000.,
            full_passes: now.full.checked_sub(old.full)?,
            slot_ms,
            acquire_ms,
            present_ms,
            ..Peak::default()
        };
        self.previous = Some(now);
        Some(Some(sample))
    }
}

#[cfg(test)]
mod tests {
    use crate::metrics::Metrics;
    #[test]
    fn attributes_deltas_and_rejects_unpaired_records() {
        let mut m = Metrics::default();
        m.song = "test".into();
        m.sample("[vk-work] 2.0 10 2 1 30 1 64 1 123 0 0 0 0");
        m.sample("[vk-present] 2.0 0.3 test 6 0 0 0 0 0 0");
        m.sample("[vk-work] 2.125 12 3 1.01 33 1.08 128 1.005 170 0 0 0 0");
        m.sample("[rhythm] mix_ms=37000 note_ms=32000");
        m.sample("[vk-present] 2.125 0.32 unavailable 7 0 0 0 0.01 0.002 0");
        m.sample("[vk-work] 3.0 12 3 1.01 33 1.08 128 1.005 170 0 0 0 0");
        m.sample("[vk-present] 4.0 0.32 test 8 0 0 0 0 0 0");
        m.sample("[vk-work] NaN");
        m.finish();
        assert_eq!(
            (
                m.frames,
                m.invalid_samples,
                m.shader_compiles,
                m.pipeline_misses
            ),
            (1, 2, 2, 3)
        );
        assert_eq!(m.vulkan_pacing.as_ref().map(|p| p.program_work), Some(1));
        let p = &m.peaks[0];
        assert_eq!(p.host_seconds, Some(2.125));
        assert_eq!(
            (p.interval_ms, p.draws, p.upload_bytes, p.full_passes),
            (125., 47, 64, 1)
        );
        assert_eq!((p.slot_ms, p.acquire_ms, p.last_note_ms), (10., 2., 32000.));
        assert!((p.create_pso_ms - 80.).abs() < 0.01);
    }
}
