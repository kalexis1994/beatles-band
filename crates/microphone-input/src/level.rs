//! One producer per endpoint. The game drains a bounded mono stream.
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Level {
    /// Root mean square amplitude relative to full scale.
    pub rms: f32,
    pub peak: f32,
}

impl Level {
    /// A linear bar in decibels from -60 dBFS to full scale.
    pub fn fill(self) -> f32 {
        (1.0 + self.rms.log10() / 3.0).clamp(0.0, 1.0)
    }

    fn smooth(self, next: Self, seconds: f32) -> Self {
        let decay = (-seconds / 0.18).exp();
        Self {
            rms: next.rms.max(self.rms * decay),
            peak: next.peak.max(self.peak * decay),
        }
    }
}

pub(crate) struct Meter {
    audio: crate::pcm::Queue,
    channels: Box<[AtomicU64]>,
    origin: Instant,
    last_write_ms: AtomicU64,
}

impl Meter {
    pub fn new(count: u16) -> Self {
        Self {
            audio: Default::default(),
            channels: (0..count).map(|_| AtomicU64::default()).collect(),
            origin: Instant::now(),
            last_write_ms: AtomicU64::default(),
        }
    }

    pub fn read_pcm(&self, destination: &mut [u8]) -> usize {
        if self.read(0).is_none() {
            return 0;
        }
        self.audio.drain(destination)
    }

    pub fn read(&self, channel: u16) -> Option<Level> {
        let age = self.origin.elapsed().as_millis() as u64 + 1;
        self.read_at(channel, age)
    }

    fn read_at(&self, channel: u16, now_ms: u64) -> Option<Level> {
        let last = self.last_write_ms.load(Ordering::Acquire);
        if last == 0 || now_ms.saturating_sub(last) > 300 {
            return None;
        }
        self.channels.get(usize::from(channel)).map(unpack)
    }

    // The source must supply complete interleaved frames. Indexing through
    // a closure also handles PulseAudio buffers without alignment assumptions.
    pub fn write(&self, samples: usize, rate: u32, sample: impl Fn(usize) -> f32) {
        let stride = self.channels.len();
        if rate == 0 || stride == 0 || samples == 0 || !samples.is_multiple_of(stride) {
            return;
        }
        let frames = (samples / stride) as f32;
        let now = self.origin.elapsed().as_millis() as u64 + 1;
        for (channel, output) in self.channels.iter().enumerate() {
            let mut sum = 0.0;
            let mut peak = 0.0_f32;
            for i in (channel..samples).step_by(stride) {
                let amplitude = sample(i);
                if amplitude.is_finite() {
                    let magnitude = amplitude.abs().min(1.0);
                    sum += magnitude * magnitude;
                    peak = peak.max(magnitude);
                }
            }
            let measured = Level {
                rms: (sum / frames).sqrt(),
                peak,
            };
            let previous = self.read_at(channel as u16, now).unwrap_or_default();
            let next = previous.smooth(measured, frames / rate as f32);
            let packed = u64::from(next.rms.to_bits()) | (u64::from(next.peak.to_bits()) << 32);
            output.store(packed, Ordering::Relaxed);
        }
        self.audio.push(samples, stride, rate, sample);
        self.last_write_ms.store(now, Ordering::Release);
    }
}

fn unpack(value: &AtomicU64) -> Level {
    let bits = value.load(Ordering::Relaxed);
    Level {
        rms: f32::from_bits(bits as u32),
        peak: f32::from_bits((bits >> 32) as u32),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stereo_inputs_do_not_cancel_or_leak_into_each_other() {
        let meter = Meter::new(2);
        let input = [0.5, -1.0, -0.5, 0.0];
        meter.write(4, 48000, |i| input[i]);
        assert_eq!(
            meter.read_at(0, 1),
            Some(Level {
                rms: 0.5,
                peak: 0.5
            })
        );
        let right = meter.read_at(1, 1).unwrap_or_default();
        assert!((right.rms - 0.5_f32.sqrt()).abs() < 0.0001);
        assert_eq!(right.peak, 1.0);
        assert_eq!(meter.read_at(2, 1), None);
        let stamp = meter.last_write_ms.load(Ordering::Relaxed);
        assert_eq!(meter.read_at(0, stamp + 301), None);
    }

    #[test]
    fn ignores_partial_frames_sanitizes_samples_and_releases_with_time() {
        let meter = Meter::new(2);
        meter.write(1, 48000, |_| 1.0);
        assert_eq!(meter.read(0), None);
        meter.write(2, 48000, |i| [f32::NAN, -4.0][i]);
        assert_eq!(meter.read_at(0, 1), Some(Level::default()));
        assert_eq!(meter.read_at(1, 1).unwrap_or_default().fill(), 1.0);
        assert_eq!(Level::default().fill(), 0.0);
        let full = Level {
            rms: 1.0,
            peak: 1.0,
        };
        let faded = full.smooth(Level::default(), 0.18);
        assert!((faded.rms - (-1.0_f32).exp()).abs() < 0.0001);
        let half = full.smooth(Level::default(), 0.09);
        assert!((half.smooth(Level::default(), 0.09).rms - faded.rms).abs() < 0.0001);
    }
}
