//! Apply gain to the same 48 kHz mono PCM that the guest receives. A test
//! drains its own capture instead of looping samples back to the speakers.
use super::Settings;
use microphone_input::{EndpointId, Level};

const UNITY: u16 = 100;
const MAXIMUM: u16 = 200;
const STEP: u16 = 5;

impl Settings {
    pub fn volume(&self, id: EndpointId) -> u16 {
        self.microphone_volumes
            .get(&id.0)
            .copied()
            .unwrap_or(UNITY)
            .min(MAXIMUM)
    }

    pub fn adjust_volume(&mut self, id: EndpointId, increase: bool) {
        let current = self.volume(id);
        let next = if increase {
            (current + STEP).min(MAXIMUM)
        } else {
            current.saturating_sub(STEP)
        };
        if next == UNITY {
            self.microphone_volumes.remove(&id.0);
        } else {
            self.microphone_volumes.insert(id.0, next);
        }
    }

    pub fn apply_volume(&self, id: EndpointId, pcm: &mut [u8]) {
        let volume = self.volume(id);
        if volume == UNITY {
            return;
        }
        let scale = f32::from(volume) / f32::from(UNITY);
        for frame in pcm.as_chunks_mut::<2>().0 {
            let sample = f32::from(i16::from_be_bytes(*frame));
            // Rust's float-to-integer cast saturates at either PCM rail.
            *frame = ((sample * scale).round() as i16).to_be_bytes();
        }
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub(crate) struct Reading {
    pub filled: u8,
    pub peak: u8,
    pub clipped: bool,
}

impl Reading {
    pub const SEGMENTS: u8 = 24;
}

#[derive(Default)]
pub(crate) struct InputMeter {
    level: Level,
    clip_frames: usize,
}

impl InputMeter {
    /// Attack immediately. Base release and overload indication on sample
    /// duration, so the meter behaves the same at different frame rates.
    pub fn push(&mut self, pcm: &[u8]) {
        let samples = pcm.as_chunks::<2>().0;
        if samples.is_empty() {
            return;
        }
        let mut energy = 0.;
        let mut peak = 0_f32;
        self.clip_frames = self.clip_frames.saturating_sub(samples.len());
        for &frame in samples {
            let value = i16::from_be_bytes(frame);
            if matches!(value, i16::MIN | i16::MAX) {
                self.clip_frames = 24_000;
            }
            let magnitude = f32::from(value).abs() / 32768.;
            peak = peak.max(magnitude);
            energy += magnitude * magnitude;
        }
        let decay = (-(samples.len() as f32) / (48_000. * 0.18)).exp();
        self.level.rms = (energy / samples.len() as f32)
            .sqrt()
            .max(self.level.rms * decay);
        self.level.peak = peak.max(self.level.peak * decay);
    }

    pub fn reading(&self) -> Reading {
        let bars =
            |rms| (Level { rms, peak: 0. }.fill() * f32::from(Reading::SEGMENTS)).round() as u8;
        Reading {
            filled: bars(self.level.rms),
            peak: bars(self.level.peak),
            clipped: self.clip_frames > 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gain_is_per_input_and_saturates_without_wrapping_or_modifying_tail() {
        let mut settings = Settings::default();
        let id = EndpointId(7);
        for _ in 0..30 {
            settings.adjust_volume(id, true);
        }
        assert_eq!(settings.volume(id), 200);
        let mut frames = [0x40, 0, 0x90, 0, 0x20, 0, 1];
        let original = frames;
        settings.apply_volume(EndpointId(8), &mut frames);
        assert_eq!(frames, original);
        settings.apply_volume(id, &mut frames);
        assert_eq!(frames, [0x7f, 255, 0x80, 0, 0x40, 0, 1]);
        for _ in 0..50 {
            settings.adjust_volume(id, false);
        }
        settings.apply_volume(id, &mut frames);
        assert_eq!(frames, [0, 0, 0, 0, 0, 0, 1]);
    }

    #[test]
    fn meter_tracks_the_post_gain_signal_and_clip_hold_is_sample_timed() {
        let id = EndpointId(7);
        let mut settings = Settings::default();
        let mut pcm = 20000_i16.to_be_bytes();
        let mut meter = InputMeter::default();
        meter.push(&pcm);
        let normal = meter.reading();
        assert!(!normal.clipped);
        for _ in 0..20 {
            settings.adjust_volume(id, true);
        }
        settings.apply_volume(id, &mut pcm);
        meter.push(&pcm);
        assert!(meter.reading().clipped && meter.reading().filled > normal.filled);
        meter.push(&[0; 48000]);
        assert!(!meter.reading().clipped && meter.reading().filled < normal.filled);
        meter.push(&vec![0; 144000]);
        assert_eq!(meter.reading(), Reading::default());
    }
}
