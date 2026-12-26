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

fn vector(bytes: &[u8], offset: usize) -> Option<[f32; 3]> {
    Some([
        scalar(bytes, offset)?,
        scalar(bytes, offset + 4)?,
        scalar(bytes, offset + 8)?,
    ])
}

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
    fn project(&self, point: [f32; 3]) -> Option<[f32; 2]> {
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
        (depth > 0. && result.iter().all(|v| v.is_finite())).then_some(result)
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
