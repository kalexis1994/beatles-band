//! Project actual label quads through the game's UI vertex transform.
//! Use normalized client coordinates so window size and DPI are independent.
use super::layout::{Bounds, Label, Role};
use input_prompts::controls::Button;

const VERTEX: usize = 80;
const QUAD: usize = 4 * VERTEX;

#[repr(C)]
pub(super) struct LabelTransform {
    model: [[f32; 4]; 3],
    clip: [[f32; 4]; 3],
    viewport: [f32; 4],
    tint: [f32; 4],
    font_width: u32,
}

fn transform(rows: &[[f32; 4]; 3], [x, y, z]: [f32; 3]) -> [f32; 3] {
    rows.map(|[a, b, c, d]| a * x + b * y + c * z + d)
}

fn read(bytes: &[u8], offset: usize) -> Option<f32> {
    let n = f32::from_be_bytes(bytes.get(offset..offset + 4)?.try_into().ok()?);
    n.is_finite().then_some(n)
}

impl LabelTransform {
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
            (1024, 0x639f949d98da27d1) if r > 0.8 && g > 0.8 && b < 0.1 => Some(Role::Row(true)),
            (1024, 0x639f949d98da27d1) if r > 0.65 && (r - g).abs() < 0.02 && b <= r + 0.02 => {
                Some(Role::Row(false))
            }
            (512, 0xbb96e801992fcd61) => Some(Role::Caption),
            (512, 0xb5b4501658f1e41f) if vertices.len() == QUAD => {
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
        let role = self.role(font, vertices)?;
        let mut bounds = None::<Bounds>;
        // The game cycles through vertex buffers. Glyph UVs, unlike addresses,
        // remain the same as the selection moves and the caption scales.
        let mut id = font as u32;
        for quad in vertices.chunks_exact(QUAD) {
            // Unused capacity in a text buffer contains degenerate quads.
            let Some(top) = self.project(quad, matches!(role, Role::Row(_))) else {
                continue;
            };
            let Some(bottom) = self.project(&quad[VERTEX * 2..], matches!(role, Role::Row(_)))
            else {
                continue;
            };
            let glyph = Bounds::between(top, bottom);
            if !(0.0001..0.12).contains(&glyph.width()) || !(0.006..0.14).contains(&glyph.height())
            {
                continue;
            }
            for byte in &quad[48..56] {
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
        Some(Label { id, bounds, role })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn focus_pulse_cannot_move_the_hit_box() {
        let mut transform = LabelTransform {
            model: [[1.1, 0., 0., 0.], [0., 1., 0., 0.], [0., 0., 1.1, 0.]],
            clip: [[1., 0., 0., 0.], [0., 0., 1., 0.], [0., 0., 0., 10.]],
            viewport: [0.5, -0.5, 0.5, 0.5],
            tint: [1., 1., 0., 1.],
            font_width: 1024,
        };
        let mut quad = [0; QUAD * 2];
        for (index, value) in [
            (0, -0.4f32),
            (8, 0.5),
            (VERTEX * 2, 0.4),
            (VERTEX * 2 + 8, -0.5),
        ] {
            quad[index..index + 4].copy_from_slice(&value.to_be_bytes());
        }
        let font = 0x639f949d98da27d1;
        let original = transform.label(&quad, font).unwrap();
        transform.model[0][0] = 1.07;
        assert_eq!(
            original.bounds,
            transform.label(&quad, font).unwrap().bounds
        );
        assert!(transform.label(&quad, 0).is_none());
        assert!(transform.label(&quad[..QUAD - 1], font).is_none());
    }
}
