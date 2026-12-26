//! Project actual label quads through the game's UI vertex transform.
//! Use normalized client coordinates so window size and DPI are independent.
use super::layout::{Bounds, Label, Role};
use input_prompts::controls::Button;

const STREAMED: usize = 80;
const PACKED: usize = 36;
const DIALOG_FONT: u64 = 0x639f949d98da27d1;
const SCENE_IDLE_FONT: u64 = 0xde1270de753c88ea;
const SCENE_FOCUS_FONT: u64 = 0x658eb0e84e95f996;

#[repr(C)]
pub(super) struct LabelTransform {
    model: [[f32; 4]; 3],
    clip: [[f32; 4]; 3],
    viewport: [f32; 4],
    tint: [f32; 4],
    font_width: u32,
    vertex_stride: u32,
}

fn transform(rows: &[[f32; 4]; 3], [x, y, z]: [f32; 3]) -> [f32; 3] {
    rows.map(|[a, b, c, d]| a * x + b * y + c * z + d)
}

fn read(bytes: &[u8], offset: usize) -> Option<f32> {
    let n = f32::from_be_bytes(bytes.get(offset..offset + 4)?.try_into().ok()?);
    n.is_finite().then_some(n)
}

impl LabelTransform {
    // Reject non-text materials before fingerprinting the atlas. Packed
    // scene decoration shares the same vertex format as menu labels.
    pub(super) fn may_be_label(&self) -> bool {
        let [r, g, _, a] = self.tint;
        self.tint.iter().all(|value| value.is_finite())
            && a >= 0.7
            && (self.vertex_stride as usize == STREAMED
                || (self.font_width == 1024 && r > 0.65 && (r - g).abs() < 0.02))
    }

    // The transition scales even the Y axis for a few frames. Match the
    // previous projected size, retaining the current camera and position.
    pub(super) fn stabilize(&mut self, bounds: &mut Bounds, previous: Bounds) {
        let sx = previous.width() / bounds.width();
        let sz = previous.height() / bounds.height();
        let base = self.model[1][1];
        self.model[0][0] = base;
        self.model[2][2] = base;
        // Allow the focus pulse and atlas substitution, but never stretch
        // a reused caption to fit a different screen layout.
        if (0.8..=1.25).contains(&sx) && (0.8..=1.25).contains(&sz) {
            self.model[0][0] *= sx;
            self.model[2][2] *= sz;
            *bounds = bounds.with_size_of(previous);
        }
    }

    fn project(&self, vertex: &[u8], stable: bool) -> Option<[f32; 2]> {
        let mut model = self.model;
        if stable {
            model[0][0] = model[1][1];
            model[2][2] = model[1][1];
        }
        let world = transform(
            &model,
            [read(vertex, 0)?, read(vertex, 4)?, read(vertex, 8)?],
        );
        let [x, y, w] = transform(&self.clip, world);
        let [sx, sy, tx, ty] = self.viewport;
        let point = [x / w * sx + tx, y / w * sy + ty];
        (w > 0.0 && point.iter().all(|v| v.is_finite())).then_some(point)
    }

    fn role(&self, font: u64, vertices: &[u8]) -> Option<Role> {
        let [r, g, b, a] = self.tint;
        if a < 0.7 {
            return None;
        }
        match (self.font_width, font) {
            (1024, DIALOG_FONT | SCENE_IDLE_FONT | SCENE_FOCUS_FONT)
                if r > 0.65 && (r - g).abs() < 0.02 && b <= r + 0.02 =>
            {
                let focused = r > 0.8 && g > 0.8 && b < 0.1;
                if font == DIALOG_FONT {
                    Some(Role::Row(focused))
                } else {
                    Some(Role::SceneRow(focused))
                }
            }
            (512, 0xbb96e801992fcd61) => Some(Role::Caption),
            (512, 0xb5b4501658f1e41f)
                if self.vertex_stride as usize == STREAMED && vertices.len() == 4 * STREAMED =>
            {
                let x = read(vertices, 48)?;
                let y = read(vertices, 52)?;
                if !(0.0..0.166).contains(&y) {
                    return None;
                }
                match x {
                    x if (0.0..0.166).contains(&x) => Some(Role::Prompt(Button::Cross)),
                    x if (0.166..0.332).contains(&x) => Some(Role::Prompt(Button::Circle)),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    pub(super) fn label(&self, vertices: &[u8], font: u64) -> Option<Label> {
        let stride = self.vertex_stride as usize;
        let uv = match stride {
            STREAMED => 48..56,
            PACKED => 12..16,
            _ => return None,
        };
        if !vertices.len().is_multiple_of(4 * stride) {
            return None;
        }
        let role = self.role(font, vertices)?;
        let mut bounds = None::<Bounds>;
        // The game cycles through vertex buffers. Glyph UVs, unlike addresses,
        // remain the same as the selection moves and the caption scales.
        let mut id = font as u32;
        for quad in vertices.chunks_exact(4 * stride) {
            // Unused capacity in a text buffer contains degenerate quads.
            let Some(top) = self.project(quad, role.is_row()) else {
                continue;
            };
            let Some(bottom) = self.project(&quad[stride * 2..], role.is_row()) else {
                continue;
            };
            let glyph = Bounds::between(top, bottom);
            if !(0.0001..0.12).contains(&glyph.width()) || !(0.006..0.14).contains(&glyph.height())
            {
                continue;
            }
            for byte in &quad[uv.clone()] {
                id = (id ^ u32::from(*byte)).wrapping_mul(16777619);
            }
            bounds = Some(bounds.map_or(glyph, |b| b.union(glyph)));
        }
        let bounds = bounds?;
        if bounds.height() > 0.14
            || bounds.width() > 1.0
            || !(0.0..1.0).contains(&bounds.center_y())
        {
            return None;
        }
        // Scene labels swap both atlas and UVs on focus. Their model-space
        // anchor and glyph count survive the swap and camera motion.
        if matches!(role, Role::SceneRow(_)) {
            id = self
                .model
                .iter()
                .fold((vertices.len() / (4 * stride)) as u32, |key, row| {
                    (key ^ row[3].to_bits()).wrapping_mul(16777619)
                });
        }
        Some(Label { id, bounds, role })
    }
}

#[cfg(test)]
#[path = "geometry_tests.rs"]
mod geometry_tests;
