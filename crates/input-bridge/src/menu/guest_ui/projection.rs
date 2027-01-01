//! Project the label's unanimated transform. The child RndText pulses on
//! focus, but its parent's world transform and line metrics stay stable.
use super::super::layout::{Bounds, Target};
use super::{Memory, word};

const RND_CAM: u32 = 0x00b0_41e8;
const RND_TEXT: u32 = 0x00b0_0608;
// Default BLES00532 safe area at 16:9, relative to the center of the client.
const HALF_VIEWPORT: f32 = 0.475;

pub(super) fn scalar(bytes: &[u8], offset: usize) -> Option<f32> {
    let value = f32::from_bits(word(bytes, offset)?);
    value.is_finite().then_some(value)
}

pub(super) fn vector(bytes: &[u8], offset: usize) -> Option<[f32; 3]> {
    Some([
        scalar(bytes, offset)?,
        scalar(bytes, offset + 4)?,
        scalar(bytes, offset + 8)?,
    ])
}

#[derive(Clone, Copy)]
pub(super) struct Camera([[f32; 3]; 4]);

impl Camera {
    pub fn read(memory: &Memory<'_>, address: u32) -> Option<Self> {
        let camera = memory.read::<0x1c0>(address)?;
        if word(&camera, 0)? != RND_CAM {
            return None;
        }
        Some(Self([
            vector(&camera, 0x180)?,
            vector(&camera, 0x190)?,
            vector(&camera, 0x1a0)?,
            vector(&camera, 0x1b0)?,
        ]))
    }
    /// Honor the active output safe area when projecting both the artwork and
    /// pointer targets. The camera transform still belongs to the panel.
    pub fn with_viewport(mut self, viewport: Option<[f32; 2]>) -> Self {
        if let Some(scales) = viewport
            && scales.iter().all(|s| (0.4..=0.5).contains(s))
        {
            for row in &mut self.0 {
                for axis in 0..2 {
                    row[axis] *= scales[axis] / HALF_VIEWPORT;
                }
            }
        }
        self
    }

    /// Translate a known component along its local X axis until
    /// its center projects onto the requested layout anchor. Perspective
    /// can change depth along this axis, so solve in homogeneous space.
    pub(super) fn horizontal_offset(
        &self,
        origin: [f32; 3],
        axis: [f32; 3],
        anchor: f32,
    ) -> Option<f32> {
        if !(0.0..=1.0).contains(&anchor) {
            return None;
        }
        let target = (anchor - 0.5) / HALF_VIEWPORT;
        let residual = |[x, _, depth]: [f32; 3]| x - target * depth;
        let dot = |v: [f32; 3]| {
            v.into_iter()
                .zip(self.0)
                .map(|(c, row)| c * residual(row))
                .sum::<f32>()
        };
        let slope = dot(axis);
        if slope.abs() <= f32::EPSILON {
            return None;
        }
        let offset = -(residual(self.0[3]) + dot(origin)) / slope;
        let position = std::array::from_fn(|i| origin[i] + axis[i] * offset);
        let projected = self.project(position)?;
        ((projected[0] - anchor).abs() < 0.00001).then_some(offset)
    }

    /// Solve the two perspective equations on a component's local X/Z plane.
    pub(super) fn plane_position(
        &self,
        origin: [f32; 3],
        right: [f32; 3],
        up: [f32; 3],
        target: [f32; 2],
    ) -> Option<[f32; 2]> {
        if !target.iter().all(|v| (0.0..=1.0).contains(v)) {
            return None;
        }
        let equation = |axis: usize| {
            let slope = (target[axis] - 0.5) / HALF_VIEWPORT;
            let residual = |v: [f32; 3]| v[axis] - slope * v[2];
            let dot = |v: [f32; 3]| {
                v.into_iter()
                    .zip(self.0)
                    .map(|(n, row)| n * residual(row))
                    .sum::<f32>()
            };
            [dot(right), dot(up), -residual(self.0[3]) - dot(origin)]
        };
        let [a, b, c] = equation(0);
        let [d, e, f] = equation(1);
        let det = a * e - b * d;
        if det.abs() <= f32::EPSILON {
            return None;
        }
        let x = (c * e - b * f) / det;
        let z = (a * f - c * d) / det;
        let check = self.project(std::array::from_fn(|i| {
            origin[i] + right[i] * x + up[i] * z
        }))?;
        check
            .into_iter()
            .zip(target)
            .all(|(p, q)| (p - q).abs() < 0.00001)
            .then_some([x, z])
    }

    pub(super) fn project(&self, point: [f32; 3]) -> Option<[f32; 2]> {
        self.project_with_depth(point).map(|(position, _)| position)
    }

    pub(super) fn project_with_depth(&self, point: [f32; 3]) -> Option<([f32; 2], f32)> {
        let [mut x, mut y, mut depth] = self.0[3];
        for (axis, [dx, dy, dz]) in point.into_iter().zip(self.0) {
            x += axis * dx;
            y += axis * dy;
            depth += axis * dz;
        }
        let result = [
            0.5 + HALF_VIEWPORT * x / depth,
            0.5 + HALF_VIEWPORT * y / depth,
        ];
        (depth.is_finite() && depth > 0. && result.iter().all(|v| v.is_finite()))
            .then_some((result, depth))
    }

    pub fn track(&self, component: &[u8], ends: [f32; 2]) -> Option<[[f32; 2]; 2]> {
        let anchor = vector(component, 0xd0)?;
        let right = vector(component, 0xa0)?;
        let endpoint = |x: f32| self.project(std::array::from_fn(|i| anchor[i] + x * right[i]));
        Some([endpoint(ends[0])?, endpoint(ends[1])?])
    }

    pub fn target(&self, memory: &Memory<'_>, id: u32, component: &[u8]) -> Option<Target> {
        self.project_label(memory, id, component, 1)
    }

    pub fn list_label(&self, memory: &Memory<'_>, id: u32, component: &[u8]) -> Option<Target> {
        self.project_label(memory, id, component, 8)
    }

    fn project_label(
        &self,
        memory: &Memory<'_>,
        id: u32,
        component: &[u8],
        max_lines: u32,
    ) -> Option<Target> {
        let anchor = vector(component, 0xd0)?;
        let right = vector(component, 0xa0)?;
        let up = vector(component, 0xc0)?;
        let text = memory.read::<0x104>(word(component, 0x148)?)?;
        let begin = word(&text, 0xfc)?;
        let size = word(&text, 0x100)?.checked_sub(begin)?;
        const LINE_BYTES: u32 = 80;
        if word(&text, 0)? != RND_TEXT
            || begin == 0
            || size == 0
            || size > max_lines * LINE_BYTES
            || size % LINE_BYTES != 0
        {
            return None;
        }
        let corner = |x: f32, z: f32| {
            self.project(std::array::from_fn(|i| {
                anchor[i] + x * right[i] + z * up[i]
            }))
        };
        // Line offsets are relative to the first baseline. The parent
        // transform already anchors the label, including its alignment.
        let mut bounds: Option<Bounds> = None;
        let mut baseline = None;
        for offset in (0..size).step_by(LINE_BYTES as usize) {
            let line = memory.read::<80>(begin.checked_add(offset)?)?;
            let height = scalar(&line, 0)?;
            let z = scalar(&line, 0x40)?;
            let center = z - *baseline.get_or_insert(z);
            let left = scalar(&line, 0x44)?;
            let width = scalar(&line, 0x48)?;
            if width <= 0. || height <= 0. {
                continue;
            }
            let top = center + height * 0.5;
            let bottom = center - height * 0.5;
            let projected =
                Bounds::between(corner(left, top)?, corner(left + width, bottom)?).union(
                    Bounds::between(corner(left, bottom)?, corner(left + width, top)?),
                );
            bounds = Some(bounds.map_or(projected, |current| current.union(projected)));
        }
        let bounds = bounds?;
        if !(0.001..=1.).contains(&bounds.width())
            || !(0.001..=0.25).contains(&bounds.height())
            || !(0.0..=1.).contains(&bounds.center_y())
        {
            return None;
        }
        Some(Target {
            id,
            bounds,
            anchor,
            scale: [right[0], up[2]],
            action: None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_meter_positions_round_trip_after_rotation_and_scaling() {
        let camera = Camera([[1., 0., 0.1], [0., 1., 0.], [0., 0., 1.], [0., 0., 1.]]);
        for scale in [0.5, 1., 2.] {
            let origin = [-0.2, 0.3, 3.];
            let right = [scale, 0.2, 0.];
            let up = [0.1, -scale, 0.];
            let target = camera
                .project(std::array::from_fn(|i| {
                    origin[i] + 0.3 * right[i] - 0.4 * up[i]
                }))
                .unwrap();
            let [x, z] = camera.plane_position(origin, right, up, target).unwrap();
            assert!((x - 0.3).abs() < 1e-5 && (z + 0.4).abs() < 1e-5);
            assert!(
                camera
                    .plane_position(origin, right, right, target)
                    .is_none()
            );
        }
    }

    #[test]
    fn local_offset_aligns_the_same_column_across_different_camera_transforms() {
        for depth in [2., 4., 8.] {
            let camera = Camera([
                [1., 0., 0.1],
                [0., 1., 0.],
                [0., 0., 1.],
                [0.3, -0.2, depth],
            ]);
            let origin = [1., 2., 0.];
            let axis = [0.7, 0., 0.1];
            for anchor in [0.25, 0.42, 0.59, 0.76] {
                let amount = camera.horizontal_offset(origin, axis, anchor).unwrap();
                let translated = std::array::from_fn(|i| origin[i] + axis[i] * amount);
                assert!((camera.project(translated).unwrap()[0] - anchor).abs() < 1e-6);
            }
        }
    }

    #[test]
    fn settings_viewport_tracks_the_guest_safe_area() {
        let sample = |scale| {
            Camera([[1., 0., 0.], [0., 1., 0.], [0.; 3], [0., 0., 1.]])
                .with_viewport(Some([scale, scale]))
                .project([1., -1., 0.])
                .unwrap()
        };
        assert_eq!(sample(0.5), [1., 0.]);
        assert_eq!(sample(0.475), sample(f32::NAN));
    }

    #[test]
    fn invalid_projection_never_produces_a_transform_edit() {
        let camera = Camera([[1., 0., 0.], [0., 1., 0.], [0., 0., 1.], [0., 0., 1.]]);
        let right = [1., 0., 0.];
        assert_eq!(camera.horizontal_offset([0.; 3], [0., 1., 0.], 0.5), None);
        assert_eq!(camera.horizontal_offset([0., 0., -2.], right, 0.5), None);
        assert_eq!(camera.horizontal_offset([0.; 3], right, f32::NAN), None);
        assert_eq!(camera.horizontal_offset([0.; 3], right, 1.1), None);
    }
}
