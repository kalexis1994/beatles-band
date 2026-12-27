//! Immutable copy of the projected menu. The vector pass uses the same
//! cell centers as pointer hit testing and never reads guest memory.
use input_prompts::glyphs::{self, Glyph};
use std::fmt::Write;

pub(crate) const VISIBLE: usize = 8;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Row {
    pub opacity: u8,
    pub y: i32,
    pub keys: [u16; 2],
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Grid {
    pub columns: [i32; 2],
    pub rows: [Row; VISIBLE],
    pub focus: Option<(usize, usize)>,
    pub listening: bool,
    /// Right edge and vertical center of the localized capture label.
    pub cancel_anchor: Option<[i32; 2]>,
    pub gamepad: Option<input_prompts::controls::Device>,
    pub first: usize,
    pub total: usize,
}

fn glyph(key: u16) -> Glyph {
    match key {
        1 => glyphs::mouse("LEFT"),
        2 => glyphs::mouse("RIGHT"),
        4 => glyphs::mouse("MIDDLE"),
        9 => glyphs::key("TAB"),
        13 => glyphs::key("RETURN"),
        32 => glyphs::key("SPACE"),
        37..=40 => glyphs::key(["LEFT", "UP", "RIGHT", "DOWN"][usize::from(key - 37)]),
        112..=123 => glyphs::key(&format!("F{}", key - 111)),
        160 => glyphs::key("L SHIFT"),
        161 => glyphs::key("R SHIFT"),
        _ => glyphs::key(&char::from(key as u8).to_string()),
    }
}

impl Grid {
    fn draw_cancel_hint(&self, svg: &mut String, scale: f32) {
        let Some([x, y]) = self.cancel_anchor else {
            return;
        };
        let escape = glyphs::key("ESC");
        let _ = write!(
            svg,
            r#"<g transform="translate({x} {y}) scale({scale}) translate(16 -32)">{}"#,
            escape.paths
        );
        if let Some(device) = self.gamepad {
            let start =
                crate::gamepad_glyph::button(device, input_prompts::controls::Button::Start as u16);
            let _ = write!(
                svg,
                r#"<g transform="translate({} 0)">{}</g>"#,
                escape.width + 10,
                start.paths
            );
        }
        svg.push_str("</g>");
    }

    pub fn draw(&self, svg: &mut String) {
        let pitch = self
            .rows
            .windows(2)
            .map(|pair| pair[1].y - pair[0].y)
            .min()
            .unwrap_or_default() as f32;
        let scale = pitch * 0.91 / 64.;
        if self.listening {
            self.draw_cancel_hint(svg, scale);
        }
        for (i, row) in self.rows.iter().enumerate() {
            let count = if self.gamepad.is_some() { 1 } else { 2 };
            for (j, x) in self.columns.iter().take(count).enumerate() {
                let key = match self.gamepad {
                    Some(device) => crate::gamepad_glyph::button(device, row.keys[j]),
                    None => glyph(row.keys[j]),
                };
                let selected = self.focus == Some((i, j));
                let _ = write!(
                    svg,
                    r#"<g transform="translate({x} {}) scale({scale})" opacity="{}">"#,
                    row.y,
                    f32::from(row.opacity) / 255.
                );
                if selected {
                    svg.push_str(r##"<rect x="-102" y="-34" width="204" height="68" rx="34" fill="#6a160e" stroke="#ffdd24" stroke-width="4"/><path fill="#ffdd24" d="M-90 0l13 -9v18zM90 0l-13 -9v18z"/>"##);
                }
                if selected && self.listening {
                    svg.push_str(r##"<rect x="-100" y="-32" width="200" height="64" rx="32" fill="#ffdc31"/><path stroke="#692406" stroke-width="11" stroke-linecap="round" d="M-23 0h1M0 0h1M23 0h1"/>"##);
                } else {
                    let _ = write!(
                        svg,
                        r#"<g transform="translate(-{} -32)">{}</g>"#,
                        key.width / 2,
                        key.paths
                    );
                }
                svg.push_str("</g>");
            }
        }
        let gap = if self.gamepad.is_some() {
            pitch * 7.5
        } else {
            (self.columns[1] - self.columns[0]) as f32
        };
        let track_x =
            self.columns[1] as f32 + gap * if self.gamepad.is_some() { 1.05 } else { 0.47 };
        for pair in self.rows.windows(2) {
            if (pair[1].y - pair[0].y) as f32 > pitch * 1.5 {
                let y = (pair[0].y + pair[1].y) / 2;
                let _ = write!(
                    svg,
                    r##"<path d="M{} {y}h{}" stroke="#fda627" stroke-width="3" stroke-linecap="round" stroke-dasharray="2 10"/>"##,
                    self.columns[0] as f32 - gap * 0.38,
                    gap * if self.gamepad.is_some() { 0.76 } else { 1.76 }
                );
            }
        }
        let track_y = self.rows[0].y as f32 - pitch * 0.4;
        let length = self.rows[VISIBLE - 1].y as f32 - track_y + pitch * 0.4;
        let unit = length / self.total as f32;
        let _ = write!(
            svg,
            r##"<g transform="translate({track_x} {track_y})" stroke-linecap="round" stroke-width="6"><path d="M0 0v{length}" stroke="#751907"/><path d="M0 {}v{}" stroke="#ffc735"/></g>"##,
            self.first as f32 * unit,
            VISIBLE as f32 * unit
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use input_prompts::controls::Device;

    #[test]
    fn cancel_hint_uses_the_edited_gamepads_menu_button_beside_escape() {
        let mut grid = Grid {
            columns: [0; 2],
            rows: [Row::default(); VISIBLE],
            focus: None,
            listening: true,
            cancel_anchor: None,
            gamepad: None,
            first: 0,
            total: VISIBLE,
        };
        let hint = |grid: &Grid| {
            let mut svg = String::new();
            grid.draw_cancel_hint(&mut svg, 0.5);
            svg
        };
        assert!(hint(&grid).is_empty());
        grid.cancel_anchor = Some([200, 300]);
        let escape = glyphs::key("ESC");
        let menu = glyphs::xbox("MENU");
        let options = input_prompts::symbols::playstation("OPTIONS");
        for device in [None, Some(Device::Xbox), Some(Device::DualSense)] {
            grid.gamepad = device;
            let svg = hint(&grid);
            assert!(svg.contains(&escape.paths));
            assert_eq!(svg.contains(&menu.paths), device == Some(Device::Xbox));
            assert_eq!(
                svg.contains(&options.paths),
                device == Some(Device::DualSense)
            );
        }
    }
}
