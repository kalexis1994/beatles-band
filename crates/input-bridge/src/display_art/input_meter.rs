//! A segmented meter in the projected row of the microphone test button.
//! Quantized levels keep the panel cache valid between visible changes.
use crate::audio::Reading;
use std::fmt::Write;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct MeterBar {
    pub center: [i32; 2],
    pub width: i32,
    pub reading: Option<Reading>,
}

impl MeterBar {
    pub(super) fn draw(self, svg: &mut String) {
        let [x, y] = self.center;
        let scale = self.width as f32 / 256.;
        let rim = if self.reading.is_some() {
            "#ffdf59"
        } else {
            "#ffdfa9"
        };
        let reading = self.reading.unwrap_or_default();
        let _ = write!(
            svg,
            r##"<g transform="translate({x} {y}) scale({scale})"><rect x="-127" y="-10" width="254" height="20" rx="10" stroke="{rim}" stroke-width="2" fill="#5b190c"/>"##
        );
        for n in 1..=Reading::SEGMENTS {
            let offset = i32::from(n) * 10 - 129;
            let color = if reading.clipped && n >= 22 {
                "#ff523e"
            } else if n == reading.peak {
                "#fff9ce"
            } else if n > reading.filled {
                "#884126"
            } else if n >= 22 {
                "#ff7e37"
            } else if n >= 17 {
                "#ffda34"
            } else {
                "#74f0a8"
            };
            let _ = write!(
                svg,
                r#"<rect x="{offset}" y="-6" width="8" height="12" rx="2" fill="{color}"/>"#
            );
        }
        svg.push_str("</g>");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn silent_and_clipped_states_draw_distinct_segments() {
        let render = |reading| {
            let mut svg = String::new();
            MeterBar {
                center: [160, 100],
                width: 256,
                reading: Some(reading),
            }
            .draw(&mut svg);
            svg
        };
        let silent = render(Reading::default());
        assert_eq!(silent.matches("#884126").count(), 24);
        let active = render(Reading {
            filled: 18,
            peak: 20,
            clipped: true,
        });
        assert_eq!(active.matches("#74f0a8").count(), 16);
        assert_eq!(active.matches("#ff523e").count(), 3);
        assert_eq!(active.matches("#fff9ce").count(), 1);
    }
}
