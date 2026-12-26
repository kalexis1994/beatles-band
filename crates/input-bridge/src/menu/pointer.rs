use super::{Action, layout::Layout};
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
}

impl Pointer {
    pub fn cancel(&mut self) {
        *self = Self::default()
    }
    pub fn leave(&mut self) {
        self.hovered = None;
        self.pressed = None;
    }
    pub fn confirm_recentered_click(&mut self, next: &Layout) -> bool {
        // SetSelectedShowing may center the requested index by recycling
        // its display slot. Only an already completed click can follow it.
        if self.pending_focus != Some(next.selected) || self.click != Some(next.selected) {
            return false;
        }
        self.leave();
        self.pending_focus = None;
        true
    }

    pub fn accepts_focus(&mut self, next: &Layout) -> bool {
        // A synchronous request must be reflected in the next snapshot.
        self.pending_focus
            .take()
            .is_none_or(|id| next.selected == id)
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
                Some(list) => Action::SelectRow {
                    component: list.component,
                    index: target,
                },
                None => Action::Focus {
                    directory: layout.directory,
                    component: target,
                },
            };
        } else if self.click.take().is_none() {
            return Action::None;
        }
        match layout.player {
            Some(player) => Action::Activate {
                component: layout.list.map_or(selected, |list| list.component),
                player,
            },
            None => Action::None,
        }
    }
}
