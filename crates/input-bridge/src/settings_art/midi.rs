//! Decoration follows the measured native label and the active tab strip.
use super::MidiArrows;
use crate::menu::Bounds;
use std::fmt::Write;

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct MidiArt {
    pub arrows: MidiArrows,
    pub title: Option<Trim>,
    pub assign: Option<Trim>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Trim {
    x: i32,
    y: i32,
    height: i32,
    width: i32,
}

impl Trim {
    pub fn at(bounds: Bounds) -> Self {
        Self {
            x: (bounds.center_x() * 1920.).round() as i32,
            y: (bounds.center_y() * 1080.).round() as i32,
            height: (bounds.height() * 1080.).round() as i32,
            width: (bounds.width() * 1920.).round() as i32,
        }
    }
}

impl MidiArt {
    pub fn draw(self, svg: &mut String) {
        for arrows in self.arrows.into_iter().flatten() {
            arrows.draw(svg);
        }
        if let Some(Trim {
            x,
            y,
            height,
            width,
        }) = self.title
        {
            let scale = height as f32 / 40.;
            for sign in [-1, 1] {
                let side = x + sign * (width / 2 + height);
                let flip = sign as f32 * scale;
                let _ = write!(
                    svg,
                    r##"<g transform="translate({side} {y}) scale({flip} {scale})" fill="#ffcd36"><circle r="4"/><path d="M12 0Q27 0 27 -14Q27 0 42 0Q27 0 27 14Q27 0 12 0M48 -2L100 0 48 2Z"/></g>"##
                );
            }
        }
        if let Some(Trim {
            x,
            y,
            height,
            width,
        }) = self.assign
        {
            // A five-pin DIN socket marks the entry into the binding editor.
            let scale = height as f32 / 40.;
            let left = x - width / 2 - height;
            let _ = write!(
                svg,
                r##"<g transform="translate({left} {y}) scale({scale})"><circle r="17" stroke="#ffd647" stroke-width="3" fill="#77190d"/><path d="M-4 15V11H4V15" fill="#ffd647"/><path d="M-10 1h.1M-7 -6h.1M0 -9h.1M7 -6h.1M10 1h.1" stroke-linecap="round" stroke="#fff0bb" stroke-width="5"/></g>"##
            );
        }
    }
}
