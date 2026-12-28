//! Anchor the timer to the current transform of its native text.
use crate::display::REVIEW_SECONDS;
use std::fmt::Write;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Countdown {
    center: [i32; 2],
    width: i32,
    seconds: u8,
}

impl Countdown {
    pub fn project(seconds: u8, [[start, _], [end, _]]: [[f32; 2]; 2], y: f32) -> Option<Self> {
        let pitch = end - start;
        if !(0.001..0.1).contains(&pitch) || !y.is_finite() {
            return None;
        }
        Some(Self {
            center: [
                (start * 1920.).round() as i32,
                (y * 1080. + pitch * 1920. * 1.15).round() as i32,
            ],
            width: (pitch * 1920. * 13.5).round() as i32,
            seconds: seconds.min(REVIEW_SECONDS),
        })
    }

    pub(super) fn draw(self, svg: &mut String) {
        let [x, y] = self.center;
        let scale = self.width as f32 / 450.;
        let tip = 450 * i32::from(self.seconds) / i32::from(REVIEW_SECONDS) - 225;
        let _ = write!(
            svg,
            r##"<g transform="translate({x} {y}) scale({scale})">
            <rect x="-230" y="-10" width="460" height="20" rx="10" fill="#771e0c" stroke="#ffb532" stroke-width="2"/>
            <path d="M-222 0H{tip}" stroke="#ffdb35" stroke-width="9" stroke-linecap="round"/>
            <circle cx="{tip}" cy="0" r="7" fill="#fff4bc"/>
        </g>"##
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn timer_follows_caption_and_scales_with_panel() {
        let small = Countdown::project(15, [[0.4, 0.], [0.41, 0.]], 0.3).unwrap();
        let large = Countdown::project(10, [[0.5, 0.], [0.52, 0.]], 0.4).unwrap();
        assert!(large.center[0] > small.center[0] && large.center[1] > small.center[1]);
        assert!((large.width - 2 * small.width).abs() <= 1);
        assert!(Countdown::project(3, [[0., 0.]; 2], 0.3).is_none());
    }
}
