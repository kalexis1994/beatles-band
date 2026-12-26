//! Each action keeps its own fade across overlapping scroll gestures.
//! The native label and vector glyph use the same opacity sample.
use crate::binding_grid::VISIBLE;
use std::time::{Duration, Instant};

#[derive(Default)]
pub(super) struct ScrollFade {
    first: Option<usize>,
    transitions: [Option<(Instant, u8)>; VISIBLE],
}

impl ScrollFade {
    pub fn sample(&mut self, first: Option<usize>, now: Instant) -> [u8; VISIBLE] {
        if let (Some(old), Some(new)) = (self.first, first) {
            if new != old {
                let previous = self.transitions;
                self.transitions = std::array::from_fn(|row| {
                    let distance = if new > old { VISIBLE - 1 - row } else { row };
                    let previous_row = (new + row).checked_sub(old);
                    let Some(&transition) = previous_row.and_then(|i| previous.get(i)) else {
                        return Some((now, 0));
                    };
                    // Soften the two rows next to the entering edge. Never
                    // restart a partially visible row from transparent.
                    if distance <= 2 {
                        let alpha = Self::opacity(transition, now);
                        Some((now, alpha.min(if distance == 1 { 155 } else { 220 })))
                    } else {
                        transition
                    }
                });
            }
        } else {
            self.transitions = [None; VISIBLE];
        }
        self.first = first;
        self.transitions
            .map(|transition| Self::opacity(transition, now))
    }

    fn opacity(transition: Option<(Instant, u8)>, now: Instant) -> u8 {
        const DURATION: Duration = Duration::from_millis(190);
        let Some((start, from)) = transition else {
            return 255;
        };
        let t =
            (now.saturating_duration_since(start).as_secs_f32() / DURATION.as_secs_f32()).min(1.);
        let eased = t * t * (3. - 2. * t);
        from + (f32::from(255 - from) * eased).round() as u8
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fade_follows_the_entering_edge_and_clears_on_page_changes() {
        let now = Instant::now();
        let mut fade = ScrollFade::default();
        assert_eq!(fade.sample(Some(0), now), [255; VISIBLE]);
        let down = fade.sample(Some(1), now);
        assert_eq!(down[7], 0);
        assert!(down[7] < down[6] && down[6] < down[5] && down[5] < down[4]);
        let middle = fade.sample(Some(1), now + Duration::from_millis(95));
        assert_eq!(middle[7], 128);
        let end = now + Duration::from_millis(200);
        assert_eq!(fade.sample(Some(1), end), [255; VISIBLE]);
        assert_eq!(fade.sample(Some(0), end)[0], 0);
        assert_eq!(fade.sample(None, end), [255; VISIBLE]);
        assert_eq!(fade.sample(Some(5), end), [255; VISIBLE]);
    }
}
