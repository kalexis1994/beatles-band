//! Hit targets in normalized client coordinates, owned by one active directory.
use super::slider::Slider;
use input_prompts::controls::Button;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Bounds {
    left: f32,
    right: f32,
    top: f32,
    bottom: f32,
}
impl Bounds {
    pub(crate) fn between([x, y]: [f32; 2], [u, v]: [f32; 2]) -> Self {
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
    pub(crate) fn center_x(self) -> f32 {
        (self.left + self.right) * 0.5
    }
    pub(crate) fn center_y(self) -> f32 {
        (self.bottom + self.top) * 0.5
    }
    pub(crate) fn width(self) -> f32 {
        self.right - self.left
    }
    pub(crate) fn height(self) -> f32 {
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
    fn distance_squared(self, [x, y]: [f32; 2]) -> f32 {
        (x - (self.left + self.right) * 0.5).powi(2) + (y - self.center_y()).powi(2)
    }
    pub(crate) fn contains(self, [x, y]: [f32; 2]) -> bool {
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
    pub(super) scale: [f32; 2],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct ListWindow {
    pub component: u32,
    pub provider: u32,
    pub first: u32,
    pub destination: u32,
    pub count: u32,
    pub slots: u32,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum ScreenKind {
    #[default]
    Menu,
    Gameplay,
    Pause,
    Difficulty,
    ControlSettings,
}

#[derive(Default)]
pub(crate) struct Layout {
    pub(super) kind: ScreenKind,
    pub(super) player: Option<u32>,
    pub(super) screen: u32,
    pub(super) directory: u32,
    pub(super) rows: Vec<Target>,
    pub(super) sliders: Vec<Slider>,
    pub(super) selected: u32,
    pub(super) list: Option<ListWindow>,
    pub(super) song_bar: Option<super::scroll::ScrollBar>,
    pub(super) prompts: Vec<Target>,
}

impl Layout {
    pub(crate) fn playing(&self) -> bool {
        self.kind == ScreenKind::Gameplay
    }

    pub(super) fn editing(&self) -> Option<&Slider> {
        self.sliders
            .iter()
            .find(|slider| slider.component == self.selected)
    }
    pub(super) fn slider_at(&self, point: [f32; 2]) -> Option<&Slider> {
        let active = self.editing();
        self.sliders.iter().find(|slider| {
            active.is_none_or(|current| current.component == slider.component)
                && slider.contains(point)
        })
    }
    pub(super) fn hit(&self, point: [f32; 2]) -> Option<u32> {
        if self.scrolling() {
            return None;
        }
        if let Some(slider) = self.slider_at(point) {
            return Some(slider.row);
        }
        let editing = self.editing().is_some();
        self.rows
            .iter()
            .filter(|_| !editing)
            .chain(&self.prompts)
            .filter(|item| item.bounds.contains(point))
            .min_by(|a, b| {
                a.bounds
                    .distance_squared(point)
                    .total_cmp(&b.bounds.distance_squared(point))
            })
            .map(|label| label.id)
    }
    pub(super) fn prompt(&self, id: u32) -> Option<Button> {
        self.prompts.iter().find(|item| item.id == id)?.action
    }
    pub(super) fn activation_component(&self) -> Option<u32> {
        // Some lists are read-only. Their selection still drives a detail
        // panel, but entering it requires an available Confirm action.
        if self.scrolling() || !self.rows.iter().any(|row| row.id == self.selected) {
            return None;
        }
        match self.list {
            Some(list) => self
                .prompts
                .iter()
                .any(|prompt| matches!(prompt.action, Some(Button::Cross)))
                .then_some(list.component),
            None => Some(self.selected),
        }
    }
    pub(super) fn scrolling(&self) -> bool {
        self.list.is_some_and(|list| list.first != list.destination)
    }
    pub(super) fn same_list(&self, other: &Self) -> bool {
        let (Some(previous), Some(current)) = (self.list, other.list) else {
            return false;
        };
        self.player == other.player
            && self.screen == other.screen
            && self.directory == other.directory
            && previous.component == current.component
            && previous.provider == current.provider
            && previous.count == current.count
            && previous.slots == current.slots
    }
    pub(super) fn same_rows(&self, other: &Self) -> bool {
        self.list == other.list
            && self.player == other.player
            && self.screen == other.screen
            && self.directory == other.directory
            && self
                .rows
                .iter()
                .map(|row| row.id)
                .eq(other.rows.iter().map(|row| row.id))
    }
}
