//! Vector content for the native per-seat handedness labels.
use super::{HEIGHT, LEFT, TOP, WIDTH};
use input_prompts::{controls::Device, symbols};
const SELECT_CELL: usize = 15;

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct StylePrompts(pub [Option<StylePrompt>; 4]);

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct StylePrompt {
    device: Device,
    center: [i32; 2],
    size: i32,
    alpha: u8,
}

impl StylePrompt {
    pub fn projected(device: Device, center: [f32; 2], height: f32, alpha: f32) -> Option<Self> {
        let x = (center[0] * 1920. - LEFT as f32).round();
        let y = (center[1] * 1080. - TOP as f32).round();
        let size = (height * 1080.).round();
        if !(1.0..=HEIGHT as f32).contains(&size)
            || !(size / 2.0..=WIDTH as f32 - size / 2.0).contains(&x)
            || !(size / 2.0..=HEIGHT as f32 - size / 2.0).contains(&y)
            || !(0.0..=1.0).contains(&alpha)
        {
            return None;
        }
        Some(Self {
            device,
            center: [x as i32, y as i32],
            size: size as i32,
            alpha: (alpha * 255.).round() as u8,
        })
    }
}

impl StylePrompts {
    pub(super) fn svg(self) -> String {
        let mut svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{WIDTH}" height="{HEIGHT}">"#
        );
        for label in self.0.into_iter().flatten() {
            let Some(glyph) = symbols::artwork(symbols::bindings(label.device)[SELECT_CELL]) else {
                continue;
            };
            let [x, y] = label.center;
            let scale = label.size as f32 / 64.;
            // Use the secondary caption tint for the button face. Keep its
            // outline opaque against the moving clouds.
            let opacity = label.alpha as f32 / 255.;
            let paths = glyph.paths.replace(input_prompts::glyphs::IVORY, "#bdb59b");
            svg += &format!(
                r#"<g transform="translate({x} {y}) scale({scale}) translate(-32 -32)" opacity="{opacity}">{}</g>"#,
                paths
            );
        }
        svg += "</svg>";
        svg
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_projections_leave_the_native_label_visible() {
        let project = |center, size| StylePrompt::projected(Device::Xbox, center, size, 1.);
        assert!(project([0.5, 0.5], 0.04).is_some());
        assert!(project([0., 0.5], 0.04).is_none());
        assert!(project([f32::NAN, 0.5], 0.04).is_none());
        assert!(project([0.5, 0.5], 0.).is_none());
        assert!(project([0.5, 0.5], f32::INFINITY).is_none());
    }
}
