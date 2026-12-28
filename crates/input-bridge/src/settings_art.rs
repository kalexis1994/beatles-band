//! The tab shapes and vector keys share the native panel's projection.
use crate::binding_grid::Grid;
use std::fmt::Write;

pub(crate) type MidiArrows =
    [Option<crate::display_art::Arrows>; crate::midi_profiles::CHANNEL_COUNT + 2];

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct SettingsArt {
    pub tabs: TabStrip,
    pub grid: Option<Grid>,
    pub midi: MidiArrows,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct TabStrip<const EDGES: usize = 4> {
    pub edges: [i32; EDGES],
    pub y: i32,
    pub height: i32,
    pub active: usize,
    pub focus: Option<usize>,
    pub controllers: Option<ControllerTabs>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct ControllerTabs {
    pub centers: [i32; crate::local_lobby::PORT_COUNT - 1],
    pub width: i32,
    pub baseline: i32,
    pub active: usize,
    pub focus: Option<usize>,
}

impl SettingsArt {
    pub fn svg(self, width: u32, height: u32, left: u32, top: u32) -> String {
        let mut svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="{left} {top} {width} {height}">"#
        );
        self.tabs.draw(&mut svg);
        for arrows in self.midi.into_iter().flatten() {
            arrows.draw(&mut svg);
        }
        if let Some(grid) = self.grid {
            grid.draw(&mut svg);
        }
        svg.push_str("</svg>");
        svg
    }
}

impl ControllerTabs {
    fn draw(self, svg: &mut String) {
        for (index, center) in self.centers.into_iter().enumerate().filter(|(_, x)| *x > 0) {
            let (color, stroke) = if index == self.active {
                ("#ffda32", 5)
            } else if self.focus == Some(index) {
                ("#fff2be", 4)
            } else {
                ("#e77920", 2)
            };
            let half = self.width * 2 / 5;
            let _ = write!(
                svg,
                r#"<path d="M{} {}H{}" stroke="{color}" stroke-width="{stroke}" stroke-linecap="round"/>"#,
                center - half,
                self.baseline,
                center + half
            );
        }
    }
}

impl<const EDGES: usize> TabStrip<EDGES> {
    pub(crate) fn draw(self, svg: &mut String) {
        if let Some(pads) = self.controllers {
            pads.draw(svg);
        }
        let h = self.height as f32 * 0.5;
        let left = self.edges[0];
        let right = self.edges[EDGES - 1];
        let y = self.y as f32;
        let base = y + h;
        let top = y - h;
        let radius = h * 0.76;
        let trim_left = left as f32 - h * 0.94;
        let trim_right = right as f32 + h * 0.94;
        let _ = write!(
            svg,
            r##"<g fill="#ffd34b"><circle cx="{trim_left}" cy="{base}" r="4"/><circle cx="{trim_right}" cy="{base}" r="4"/></g>"##
        );
        for (index, pair) in self.edges.windows(2).enumerate() {
            let active = index == self.active;
            let hot = self.focus == Some(index);
            let x = pair[0] as f32 + 4.;
            let end = pair[1] as f32 - 4.;
            let color = if active {
                "#ffda32"
            } else if hot {
                "#fff2be"
            } else {
                "#e77920"
            };
            // Keep the native caption clear of the focus and selection artwork.
            let fill = if active || hot { "none" } else { "#580d041c" };
            let stroke = if active { 4. } else { 2.5 };
            let _ = write!(
                svg,
                r##"<path d="M{x} {base}V{}Q{x} {top} {} {top}H{}Q{end} {top} {end} {}V{base}" stroke="{color}" stroke-width="{stroke}" fill="{fill}"/>"##,
                top + radius,
                x + radius,
                end - radius,
                top + radius
            );
            if active {
                let center = (x + end) * 0.5;
                let _ = write!(
                    svg,
                    r##"<path d="M{trim_left} {base}H{x}M{end} {base}H{trim_right}" stroke="#ffbc24" stroke-width="3.5" stroke-linecap="round"/><path d="M{center} {base}l-10 -5h20z" fill="#ffdc30"/>"##
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use resvg::{tiny_skia, usvg};

    fn render_tabs(active: usize, hovered: usize) -> (TabStrip, tiny_skia::Pixmap) {
        let tabs = TabStrip {
            edges: [40, 240, 400, 560],
            y: 64,
            height: 44,
            active,
            focus: Some(hovered),
            controllers: None,
        };
        let svg = SettingsArt {
            tabs,
            grid: None,
            midi: Default::default(),
        }
        .svg(600, 100, 0, 0);
        let tree = usvg::Tree::from_str(&svg, &Default::default()).unwrap();
        let mut image = tiny_skia::Pixmap::new(600, 100).unwrap();
        resvg::render(&tree, tiny_skia::Transform::identity(), &mut image.as_mut());
        (tabs, image)
    }

    #[test]
    fn divider_keeps_the_panel_visible_below_the_line_and_across_the_active_gap() {
        for active in 0..3 {
            let (tabs, image) = render_tabs(active, (active + 1) % 3);
            let base = (tabs.y + tabs.height / 2) as u32;
            for x in 40..560 {
                assert_eq!(image.pixel(x, base + 3).unwrap().alpha(), 0);
            }
            for (index, edges) in tabs.edges.windows(2).enumerate() {
                let x = (edges[0] + 24) as u32;
                assert_eq!(image.pixel(x, base).unwrap().alpha() > 0, index != active);
            }
        }
    }

    #[test]
    fn selected_and_hovered_tabs_only_draw_around_the_caption() {
        for active in 0..3 {
            let hovered = (active + 1) % 3;
            let (tabs, image) = render_tabs(active, hovered);
            for tab in [active, hovered] {
                let x = ((tabs.edges[tab] + tabs.edges[tab + 1]) / 2) as u32;
                assert!(image.pixel(x, 42).unwrap().alpha() > 0);
                for y in 49..79 {
                    assert_eq!(image.pixel(x, y).unwrap().alpha(), 0);
                }
            }
        }
    }
}
