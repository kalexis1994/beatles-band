use super::{
    Action,
    layout::{Layout, ScreenKind},
};
use input_prompts::controls::Button;

pub(super) enum PointerEvent {
    Move,
    Press,
    Release,
    Leave,
}

#[derive(Default)]
pub(super) struct Pointer {
    pub hovered: Option<u32>,
    pressed: Option<u32>,
    click: Option<u32>,
    pending_focus: Option<u32>,
    awaiting_list_actions: bool,
}

impl Pointer {
    pub fn cancel(&mut self) {
        *self = Self::default()
    }
    pub fn leave(&mut self) {
        self.hovered = None;
        self.pressed = None;
    }
    pub fn tracks_click(&self, selected: u32) -> bool {
        self.pending_focus == Some(selected) && self.click == Some(selected)
    }
    // The footer can refresh while focus moves between ordinary rows.
    // Only invalidate a gesture whose own action disappeared or changed.
    pub fn reconcile_prompts(&mut self, previous: &Layout, next: &Layout) {
        let unchanged = |id: &u32| {
            previous.prompt(*id).map(|action| action as u16)
                == next.prompt(*id).map(|action| action as u16)
        };
        self.pressed = self.pressed.filter(unchanged);
        self.click = self.click.filter(unchanged);
    }
    pub fn accepts_focus(&mut self, next: &Layout) -> bool {
        let Some(id) = self.pending_focus else {
            return true;
        };
        if next.selected != id {
            return false;
        }
        // List scripts refresh their available actions after selection.
        // Revalidate on a subsequent poll before committing a queued click.
        if next.list.is_some() && self.click == Some(id) && !self.awaiting_list_actions {
            self.awaiting_list_actions = true;
        } else {
            self.pending_focus = None;
            self.awaiting_list_actions = false;
        }
        true
    }
    pub fn event(&mut self, hit: Option<u32>, event: PointerEvent) {
        self.hovered = hit;
        match event {
            PointerEvent::Press => {
                self.click = None;
                self.pressed = hit;
            }
            PointerEvent::Release => {
                self.click = self.pressed.take().filter(|id| Some(*id) == hit);
            }
            PointerEvent::Move => {}
            PointerEvent::Leave => self.leave(),
        }
    }
    pub fn read(&mut self, layout: &Layout) -> Action {
        if self.pending_focus.is_some() {
            return Action::None;
        }
        let Some(target) = self.click.or(self.hovered) else {
            return Action::None;
        };
        let selected = layout.selected;
        if layout.editing().is_some() {
            return match self.click.take().and_then(|id| layout.prompt(id)) {
                Some(Button::Circle) => Action::Back,
                Some(Button::Cross) => Action::Confirm,
                _ => Action::None,
            };
        }
        if let Some(button) = layout.prompt(target) {
            if self.click.take().is_none() {
                return Action::None;
            }
            if matches!(button, Button::Circle) {
                return Action::Back;
            }
        } else if target != selected {
            if !layout.rows.iter().any(|row| row.id == target) {
                return Action::None;
            }
            self.pending_focus = Some(target);
            return match layout.list {
                // The list's scroll event also refreshes dependent panels.
                // Both logical indices are bounded by the signed provider count.
                Some(list) => Action::Scroll {
                    component: list.component,
                    delta: target as i32 - selected as i32,
                },
                None => Action::Focus {
                    directory: layout.directory,
                    component: target,
                },
            };
        } else if self.click.take().is_none() {
            return Action::None;
        }
        match (layout.activation_component(), layout.player) {
            // Pause and per-seat difficulty scripts route confirmation
            // through the pad owner. Only the desktop poll consumes this.
            (Some(_), _) if matches!(layout.kind, ScreenKind::Pause | ScreenKind::Difficulty) => {
                Action::Confirm
            }
            (Some(_), Some(_)) if layout.list.is_some() => Action::Confirm,
            (Some(component), Some(player)) => Action::Activate { component, player },
            _ => Action::None,
        }
    }
}
