//! Build actions from one completed UI pass. Neighbouring labels in the
//! same column as a yellow selection form a list. Headers stay inert.
use input_prompts::controls::Button;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Bounds {
    left: f32,
    right: f32,
    top: f32,
    bottom: f32,
}
impl Bounds {
    pub fn between([x, y]: [f32; 2], [u, v]: [f32; 2]) -> Self {
        Self {
            left: x.min(u),
            right: x.max(u),
            top: y.min(v),
            bottom: y.max(v),
        }
    }
    pub fn union(self, other: Self) -> Self {
        Self {
            left: self.left.min(other.left),
            right: self.right.max(other.right),
            top: self.top.min(other.top),
            bottom: self.bottom.max(other.bottom),
        }
    }
    pub fn center_y(self) -> f32 {
        (self.bottom + self.top) * 0.5
    }
    pub fn width(self) -> f32 {
        self.right - self.left
    }
    pub fn height(self) -> f32 {
        self.bottom - self.top
    }
    pub fn with_size_of(self, reference: Self) -> Self {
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
    fn adjacent(self, other: Self) -> bool {
        let distance = (self.center_y() - other.center_y()).abs();
        let height = self.height().max(other.height());
        distance > 0.55 * height
            && distance < 1.95 * height
            && self.height().min(other.height()) > 0.7 * height
            && self.left < other.right
            && self.right > other.left
    }
}

#[derive(Clone, Copy)]
pub(super) enum Role {
    Row(bool),
    SceneRow(bool),
    Prompt(Button),
    Caption,
}
impl Role {
    pub fn is_row(self) -> bool {
        matches!(self, Self::Row(_) | Self::SceneRow(_))
    }
    fn focused(self) -> bool {
        matches!(self, Self::Row(true) | Self::SceneRow(true))
    }
}
#[derive(Clone, Copy)]
pub(super) struct Label {
    pub id: u32,
    pub role: Role,
    pub bounds: Bounds,
}

#[derive(Default)]
pub(super) struct Layout {
    pub rows: Vec<Label>,
    pub selected: usize,
    prompts: Vec<Label>,
}

impl Layout {
    pub fn collect(labels: &[Label]) -> Self {
        let mut menu = Self::default();
        // Front-end dialogs can be drawn over a still-focused 3D scene.
        // Only the topmost list may drive the pad.
        let dialog = labels
            .iter()
            .any(|item| matches!(item.role, Role::Row(true)));
        for &label in labels {
            match label.role {
                Role::Row(_) if dialog => menu.rows.push(label),
                Role::SceneRow(_) if !dialog => menu.rows.push(label),
                Role::Prompt(_) if label.bounds.center_y() > 0.8 => {
                    let mut action = label;
                    for caption in labels.iter().filter(|l| matches!(l.role, Role::Caption)) {
                        let gap = (label.bounds.left - caption.bounds.right)
                            .max(caption.bounds.left - label.bounds.right);
                        if (caption.bounds.center_y() - label.bounds.center_y()).abs() < 0.018
                            && (-0.008..0.025).contains(&gap)
                        {
                            action.bounds = label.bounds.union(caption.bounds);
                            action.id = caption.id;
                        }
                    }
                    menu.prompts.push(action);
                }
                _ => {}
            }
        }
        menu.rows
            .sort_by(|a, b| a.bounds.center_y().total_cmp(&b.bounds.center_y()));
        let focused = |row: &Label| row.role.focused();
        if menu.rows.iter().filter(|row| focused(row)).count() != 1 {
            menu.rows.clear();
            return menu;
        }
        if let Some(index) = menu.rows.iter().position(focused) {
            let mut start = index;
            let mut end = index;
            while start > 0
                && menu.rows[start]
                    .bounds
                    .adjacent(menu.rows[start - 1].bounds)
            {
                start -= 1
            }
            while end + 1 < menu.rows.len()
                && menu.rows[end].bounds.adjacent(menu.rows[end + 1].bounds)
            {
                end += 1
            }
            menu.rows.truncate(end + 1);
            menu.rows.drain(..start);
            menu.selected = index - start;
        }
        menu
    }

    pub fn hit(&self, point: [f32; 2]) -> Option<u32> {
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
    pub fn prompt(&self, id: u32) -> Option<Button> {
        self.prompts.iter().find_map(|label| match label.role {
            Role::Prompt(button) if label.id == id => Some(button),
            _ => None,
        })
    }
    pub fn same_targets(&self, other: &Self) -> bool {
        self.rows.iter().chain(&self.prompts).map(|l| l.id).eq(other
            .rows
            .iter()
            .chain(&other.prompts)
            .map(|l| l.id))
    }
}
