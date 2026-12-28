//! One microphone device is delivered as a single 48 kHz stream. A stalled
//! reader loses old samples instead of accumulating seconds of input latency.
use std::collections::VecDeque;
use std::sync::Mutex;

const RATE: u32 = 48_000;
const CAPACITY: usize = 4800;

struct Buffer {
    samples: VecDeque<i16>,
    phase: u32,
    previous: Option<f32>,
}

pub(crate) struct Queue(Mutex<Buffer>);

impl Default for Queue {
    fn default() -> Self {
        Self(Mutex::new(Buffer {
            samples: VecDeque::with_capacity(CAPACITY),
            phase: 0,
            previous: None,
        }))
    }
}

impl Queue {
    pub fn push(&self, count: usize, stride: usize, rate: u32, sample: impl Fn(usize) -> f32) {
        if !(8000..=768000).contains(&rate) {
            return;
        }
        // The capture thread cannot wait on an emulated read.
        let Ok(mut buffer) = self.0.try_lock() else {
            return;
        };
        for start in (0..count).step_by(stride) {
            let value = (start..start + stride)
                .map(&sample)
                .filter(|v| v.is_finite())
                .sum::<f32>()
                / stride as f32;
            let current = value.clamp(-1.0, 1.0);
            let previous = buffer.previous.replace(current).unwrap_or(current);
            buffer.phase += RATE;
            while buffer.phase >= rate {
                buffer.phase -= rate;
                let fraction = buffer.phase as f32 / RATE as f32;
                let value = current + (previous - current) * fraction;
                if buffer.samples.len() == CAPACITY {
                    buffer.samples.pop_front();
                }
                buffer.samples.push_back((value * 32768.0).round() as i16);
            }
        }
    }

    pub fn drain(&self, output: &mut [u8]) -> usize {
        let Ok(mut buffer) = self.0.lock() else {
            return 0;
        };
        let frames = buffer.samples.len().min(output.len() / 2);
        for (bytes, sample) in output
            .as_chunks_mut::<2>()
            .0
            .iter_mut()
            .zip(buffer.samples.drain(..frames))
        {
            *bytes = sample.to_be_bytes();
        }
        frames * 2
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn downmix_is_signed_big_endian_and_never_writes_a_partial_frame() {
        let audio = Queue::default();
        audio.push(6, 2, RATE, |i| [-1., -1., 0., 1., 1., 1.][i]);
        let mut bytes = [99; 5];
        assert_eq!(audio.drain(&mut bytes), 4);
        assert_eq!(bytes, [128, 0, 64, 0, 99]);
        assert_eq!(audio.drain(&mut bytes), 2);
        assert_eq!(bytes[..2], [127, 255]);
        assert_eq!(audio.drain(&mut bytes), 0);
    }
    #[test]
    fn fractional_rate_survives_block_boundaries_and_stale_audio_is_bounded() {
        let audio = Queue::default();
        for _ in 0..3 {
            audio.push(147, 1, 44100, |_| 0.5);
        }
        let mut output = [0; 12000];
        assert_eq!(audio.drain(&mut output), 960);
        audio.push(CAPACITY + 1, 1, RATE, |i| if i == 0 { -1. } else { 0. });
        assert_eq!(audio.drain(&mut output), CAPACITY * 2);
        assert_eq!(output[..2], [0, 0]);
    }
}
