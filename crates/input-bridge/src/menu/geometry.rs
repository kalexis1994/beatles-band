//! Draw-only measurements for suppressing animated scaling and atlas swaps.
//! Never used for pointer routing, target identity, or focus.
use super::layout::Bounds;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Role {
    Row,
    SceneRow,
    Caption,
}
pub(super) struct Label {
    pub role: Role,
    pub bounds: Bounds,
    pub anchor: [f32; 3],
}

const STREAMED: usize = 80;
const PACKED: usize = 36;
const DIALOG_FONT: u64 = 0x639f949d98da27d1;
const SCENE_IDLE_FONT: u64 = 0xde1270de753c88ea;
const SCENE_FOCUS_FONT: u64 = 0x658eb0e84e95f996;

#[repr(C)]
pub(super) struct LabelTransform {
    model: [[f32; 4]; 3],
    clip: [[f32; 4]; 3],
    pub(super) viewport: [f32; 4],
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

    // The text child animates on all three axes. Dialog labels share the
    // component's basis even when the first draw is mid-transition.
    pub(super) fn use_component_scale(&mut self, [x, z]: [f32; 2]) {
        self.model[0][0] = x;
        self.model[2][2] = z;
    }

    // The scene uses two atlases. Match the previous projected size,
    // retaining the current camera and position.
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

    pub(super) fn label(&self, vertices: &[u8], font: u64) -> Option<Label> {
        let role = match (self.font_width, font) {
            (1024, DIALOG_FONT) => Role::Row,
            (1024, SCENE_IDLE_FONT | SCENE_FOCUS_FONT) => Role::SceneRow,
            (512, 0xbb96e801992fcd61) => Role::Caption,
            _ => return None,
        };
        let stride = self.vertex_stride as usize;
        if !matches!(stride, STREAMED | PACKED) {
            return None;
        }
        if !vertices.len().is_multiple_of(4 * stride) {
            return None;
        }
        let mut bounds = None::<Bounds>;
        for quad in vertices.chunks_exact(4 * stride) {
            // Unused capacity in a text buffer contains degenerate quads.
            let Some(top) = self.project(quad, role != Role::Caption) else {
                continue;
            };
            let Some(bottom) = self.project(&quad[stride * 2..], role != Role::Caption) else {
                continue;
            };
            let glyph = Bounds::between(top, bottom);
            if !(0.0001..0.12).contains(&glyph.width()) || !(0.006..0.14).contains(&glyph.height())
            {
                continue;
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
        Some(Label {
            anchor: self.model.map(|row| row[3]),
            bounds,
            role,
        })
    }
}

#[cfg(test)]
#[path = "geometry_tests.rs"]
mod geometry_tests;
