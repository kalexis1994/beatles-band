//! The note highway originally ran once per 60 Hz blank. Its linear
//! visibility ramp and its exponential filters need different conversions.
use super::steps::Cadence;

fn elapsed_frames(seconds: f64) -> Option<f64> {
    // Treat a seek or a large discontinuity as one native update.
    (0.0..=0.25)
        .contains(&seconds)
        .then(|| seconds * Cadence::Full.hz())
}

/// The guest still chooses the direction and clamps the ramp at its endpoints.
pub(super) fn fade_step(step: f64, seconds: f64) -> f64 {
    elapsed_frames(seconds).map_or(step, |frames| step * frames)
}

/// Compose the fraction remaining after fractional native frames. Using
/// log1p/expm1 keeps small weights accurate even at high refresh rates.
pub(super) fn smoothing_weight(weight: f64, seconds: f64) -> f64 {
    let Some(frames) = elapsed_frames(seconds) else {
        return weight;
    };
    if frames == 1.0 || !(0.0..=1.0).contains(&weight) {
        return weight;
    }
    if frames == 0.0 {
        return 0.0;
    }
    if weight == 1.0 {
        return 1.0;
    }
    -((-weight).ln_1p() * frames).exp_m1()
}

#[cfg(test)]
mod tests;
