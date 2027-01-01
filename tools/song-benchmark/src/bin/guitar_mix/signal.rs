//! Compare stereo blocks only after lining up the common waveform. The
//! note clock is a coarse anchor. Queue depth can vary across launches.
pub type Frame = [f32; 2];
pub const FRAMES_PER_MS: usize = 48;
const SEARCH: usize = 100 * FRAMES_PER_MS;
const BLOCK: usize = 100 * FRAMES_PER_MS;

#[derive(Debug)]
pub struct Difference {
    pub offset_frames: isize,
    pub correlation: f64,
    pub residual_db: f64,
    pub level_delta_db: f64,
    pub reference_db: f64,
    pub tone_delta_db: f64,
}

fn db(ratio: f64) -> f64 {
    10. * ratio.max(1e-15).log10()
}

fn energy(a: &[Frame], b: &[Frame], stride: usize) -> (f64, f64, f64) {
    let (mut aa, mut ab, mut bb) = (0., 0., 0.);
    for ([l, r], [x, y]) in a.iter().zip(b).step_by(stride) {
        let (l, r, x, y) = (f64::from(*l), f64::from(*r), f64::from(*x), f64::from(*y));
        aa += l * l + r * r;
        ab += l * x + r * y;
        bb += x * x + y * y;
    }
    (aa, ab, bb)
}

fn correlation((aa, ab, bb): (f64, f64, f64)) -> f64 {
    ab / (aa * bb).sqrt().max(f64::EPSILON)
}

// RMS spread of gain changes across octave bands. Subtracting mean
// gain distinguishes changes in spectral balance from a volume control.
// This measures the final stereo mix, including other instruments.
fn spectral_change(source: &[Frame], target: &[Frame]) -> f64 {
    let gains = [125., 250., 500., 1000., 2000., 4000., 8000.].map(|hz| {
        let omega = std::f64::consts::TAU * hz / 48000.;
        let alpha = omega.sin() / (2. * 2f64.sqrt());
        let b = alpha / (1. + alpha);
        let a1 = -2. * omega.cos() / (1. + alpha);
        let a2 = (1. - alpha) / (1. + alpha);
        let power = |signal: &[Frame]| {
            let mut sum = 1e-12;
            let mut z1 = [0.; 2];
            let mut z2 = [0.; 2];
            for (i, frame) in signal.iter().enumerate() {
                for channel in 0..2 {
                    let input = b * f64::from(frame[channel]);
                    let out = input + z1[channel];
                    z1[channel] = z2[channel] - a1 * out;
                    z2[channel] = -input - a2 * out;
                    if i >= 10 * FRAMES_PER_MS {
                        sum += out * out;
                    }
                }
            }
            sum
        };
        db(power(target) / power(source))
    });
    let mean = gains.iter().sum::<f64>() / gains.len() as f64;
    (gains.iter().map(|g| (g - mean).powi(2)).sum::<f64>() / gains.len() as f64).sqrt()
}

/// Search every lag with sparse probes, then recheck using all samples.
/// Reject near-silence and incomplete windows rather than matching zeros.
pub fn compare(reference: &[Frame], other: &[Frame], a: usize, b: usize) -> Option<Difference> {
    let source = reference.get(a..a.checked_add(BLOCK)?)?;
    let target = other.get(b.checked_sub(SEARCH)?..b.checked_add(SEARCH + BLOCK)?)?;
    let offset = (0..=2 * SEARCH)
        .map(|i| (i, correlation(energy(source, &target[i..], 31))))
        .max_by(|a, b| a.1.total_cmp(&b.1))?
        .0;
    let (aa, ab, bb) = energy(source, &target[offset..], 1);
    let samples = (BLOCK * 2) as f64;
    if aa.min(bb) < samples * 1e-8 {
        return None;
    }
    Some(Difference {
        tone_delta_db: spectral_change(source, &target[offset..offset + BLOCK]),
        offset_frames: offset as isize - SEARCH as isize,
        correlation: correlation((aa, ab, bb)),
        residual_db: db((aa + bb - 2. * ab) / aa),
        level_delta_db: db(bb / aa),
        reference_db: db(aa / samples),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delays_do_not_hide_gain_or_channel_changes() -> Result<(), &'static str> {
        let mut seed = 1u32;
        let reference: Vec<Frame> = (0..BLOCK)
            .map(|_| {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                [seed as i32 as f32 / i32::MAX as f32, 0.25]
            })
            .collect();
        let mut other = vec![[0.; 2]; BLOCK + 2 * SEARCH];
        let index = SEARCH - 971;
        other[index..index + BLOCK].copy_from_slice(&reference);
        let same = compare(&reference, &other, 0, SEARCH).ok_or("Missing aligned block")?;
        assert_eq!(same.offset_frames, -971);
        assert!(same.residual_db < -120.);
        for sample in &mut other {
            *sample = sample.map(|value| value * 0.5);
        }
        let quieter = compare(&reference, &other, 0, SEARCH).ok_or("Missing aligned block")?;
        assert!((quieter.level_delta_db + 6.02).abs() < 0.01);
        assert!(quieter.correlation > 0.9999);
        assert!(quieter.tone_delta_db < 0.001);
        for sample in &mut other {
            sample[1] *= -1.;
        }
        let changed = compare(&reference, &other, 0, SEARCH).ok_or("Missing aligned block")?;
        assert!(changed.correlation < 0.9);
        assert!(changed.residual_db > quieter.residual_db);
        Ok(())
    }

    #[test]
    fn detects_changed_spectral_balance() {
        let mut input = vec![[0.; 2]; BLOCK];
        let mut output = input.clone();
        for i in 0..BLOCK {
            let phase = std::f32::consts::TAU * i as f32 / 48000.;
            let low = 0.4 * (250. * phase).sin();
            let high = 0.4 * (4000. * phase).sin();
            input[i] = [low + high; 2];
            output[i] = [low + 0.1 * high; 2];
        }
        assert!(spectral_change(&input, &output) > 4.);
    }

    #[test]
    fn rejects_missing_or_silent_windows() {
        let quiet = vec![[0.; 2]; BLOCK + 2 * SEARCH];
        assert!(compare(&quiet, &quiet, 0, SEARCH).is_none());
        assert!(compare(&quiet, &quiet, 0, 0).is_none());
        assert!(compare(&quiet, &quiet, usize::MAX, SEARCH).is_none());
    }
}
