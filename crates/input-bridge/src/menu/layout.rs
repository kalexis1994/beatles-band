//! Hit targets in normalized client coordinates, owned by one active directory.
use input_prompts::controls::Button;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Bounds {
    left: f32,
    right: f32,
    top: f32,
    bottom: f32,
}
impl Bounds {
    pub(super) fn between([x, y]: [f32; 2], [u, v]: [f32; 2]) -> Self {
        Self {
            left: x.min(u),
            right: x.max(u),
            top: y.min(v),
            bottom: y.max(v),
        }
    }
    pub(super) fn union(self, other: Self) -> Self {
        Self {
            left: self.left.min(other.left),
            right: self.right.max(other.right),
            top: self.top.min(other.top),
            bottom: self.bottom.max(other.bottom),
        }
    }
    pub(super) fn center_y(self) -> f32 {
        (self.bottom + self.top) * 0.5
    }
    pub(super) fn width(self) -> f32 {
        self.right - self.left
    }
    pub(super) fn height(self) -> f32 {
        self.bottom - self.top
    }
    pub(super) fn with_size_of(self, reference: Self) -> Self {
        let x = (self.left + self.right) * 0.5;
        let y = self.center_y();
        let half_width = reference.width() * 0.5;
        let half_height = reference.height() * 0.5;
        Self {
            left: x - half_width,
            right: x + half_width,
            top: y - half_height,
            bottom: y + half_height,
        }
    }
    fn contains(self, [x, y]: [f32; 2]) -> bool {
        (self.left - 0.006..=self.right + 0.006).contains(&x)
            && (self.top - 0.004..=self.bottom + 0.004).contains(&y)
    }
}
#[derive(Clone, Copy)]
pub(super) struct Target {
    pub(super) id: u32,
    pub(super) bounds: Bounds,
    pub(super) action: Option<Button>,
    pub(super) anchor: [f32; 3],
}

#[derive(Default)]
pub(crate) struct Layout {
    pub(super) screen: u32,
    pub(super) directory: u32,
    pub(super) rows: Vec<Target>,
    pub(super) selected: usize,
    pub(super) prompts: Vec<Target>,
}

impl Layout {
    pub(super) fn hit(&self, point: [f32; 2]) -> Option<u32> {
        self.rows
            .iter()
            .chain(&self.prompts)
            .filter(|item| item.bounds.contains(point))
            .min_by(|a, b| {
                (a.bounds.center_y() - point[1])
                    .abs()
                    .total_cmp(&(b.bounds.center_y() - point[1]).abs())
            })
            .map(|label| label.id)
    }
    pub(super) fn prompt(&self, id: u32) -> Option<Button> {
        self.prompts.iter().find(|item| item.id == id)?.action
    }
    pub(super) fn same_targets(&self, other: &Self) -> bool {
        self.screen == other.screen
            && self.directory == other.directory
            && self
                .rows
                .iter()
                .chain(&self.prompts)
                .map(|l| (l.id, l.action.map(|b| b as u16)))
                .eq(other
                    .rows
                    .iter()
                    .chain(&other.prompts)
                    .map(|l| (l.id, l.action.map(|b| b as u16))))
    }
}
