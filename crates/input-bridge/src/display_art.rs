//! Vector adornments for the output page. Coordinates are projected from the
//! owning BandButton, in the same reference viewport as the binding grid.
use std::fmt::Write;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Check {
    pub center: [i32; 2],
    pub radius: i32,
    pub enabled: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Arrows {
    pub ends: [i32; 2],
    pub y: i32,
    pub height: i32,
    pub focused: bool,
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Artwork {
    pub tabs: Option<crate::settings_art::TabStrip<3>>,
    pub selectors: [Option<Arrows>; crate::display::Control::SELECTORS],
    pub checks: [Option<Check>; 4],
}

impl Artwork {
    pub fn svg(self, width: u32, height: u32, left: u32, top: u32) -> String {
        let mut svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="{left} {top} {width} {height}">"#
        );
        if let Some(tabs) = self.tabs {
            tabs.draw(&mut svg);
        }
        for check in self.checks.into_iter().flatten() {
            let [x, y] = check.center;
            let scale = check.radius as f32 / 20.;
            let _ = write!(
                svg,
                r##"<g transform="translate({x} {y}) scale({scale})" stroke="#fff9eb" stroke-width="3.4"><circle r="20" fill="none"/>"##
            );
            if check.enabled {
                svg.push_str(r##"<path d="M-18 1 L-12 -5 L-5 2 L16 -20 L22 -14 L-5 15 Z" fill="#4c4646" stroke-linejoin="round"/>"##);
            }
            svg.push_str("</g>");
        }
        for arrows in self.selectors.into_iter().flatten() {
            let color = if arrows.focused { "#ffe000" } else { "#fff1d8" };
            for (x, direction) in arrows.ends.into_iter().zip([-1., 1.]) {
                let scale = arrows.height as f32 / 24.;
                let _ = write!(
                    svg,
                    r#"<path transform="translate({x} {}) scale({} {scale})" d="M-9 -12 L9 0 L-9 12 Z" fill="{color}" stroke-linejoin="round" stroke="{color}" stroke-width="1.5"/>"#,
                    arrows.y,
                    scale * direction
                );
            }
        }
        svg.push_str("</svg>");
        svg
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn toggling_a_check_changes_only_its_mark() {
        let mut art = Artwork::default();
        let render = |art: Artwork| {
            let tree =
                resvg::usvg::Tree::from_str(&art.svg(100, 100, 0, 0), &Default::default()).unwrap();
            let mut image = resvg::tiny_skia::Pixmap::new(100, 100).unwrap();
            resvg::render(&tree, Default::default(), &mut image.as_mut());
            image
        };
        art.checks[0] = Some(Check {
            center: [50, 50],
            radius: 20,
            enabled: false,
        });
        let off = render(art);
        art.checks[0].as_mut().unwrap().enabled = true;
        let on = render(art);
        assert_eq!(off.pixel(50, 50).unwrap().alpha(), 0);
        assert!(on.pixel(50, 50).unwrap().alpha() > 0);
        assert_eq!(off.pixel(30, 50), on.pixel(30, 50));
    }
}
