use super::layout::Layout;
use input_prompts::controls::Button;

// The native selection is authoritative. Never confirm until the GPU has
// presented the requested row as focused, including on a fast move + click.
#[derive(Default)]
pub(super) struct Pointer {
    pub hovered: Option<u32>,
    pressed: Option<u32>,
    click: Option<u32>,
    waiting_for_change: Option<usize>,
    waiting_frames: u8,
    release: bool,
}

impl Pointer {
    pub fn cancel(&mut self) {
        *self = Self::default();
    }

    // Leaving the client area cancels a drag. A release already accepted
    // over its original target still needs to finish native navigation.
    pub fn leave(&mut self) {
        self.hovered = None;
        self.pressed = None;
    }
    pub fn awaiting_focus(&self) -> bool {
        self.waiting_for_change.is_some()
    }

    pub fn update(&mut self, current: &Layout, next: &Layout) {
        let same_rows = current
            .rows
            .iter()
            .map(|row| row.id)
            .eq(next.rows.iter().map(|row| row.id));
        if !current.same_targets(next) && !(same_rows && self.awaiting_focus()) {
            self.cancel();
            return;
        }
        if let Some(previous) = self.waiting_for_change {
            if previous != next.selected {
                self.waiting_for_change = None;
                self.waiting_frames = 0;
            } else {
                self.waiting_frames += 1;
                if self.waiting_frames >= 20 {
                    self.cancel()
                }
            }
        }
    }
    pub fn event(&mut self, hit: Option<u32>, event: u32) {
        self.hovered = hit;
        match event {
            1 => {
                self.click = None;
                self.pressed = hit;
            }
            2 if self.pressed.take() == hit => self.click = hit,
            _ => {}
        }
    }
    pub fn read(&mut self, layout: &Layout) -> u16 {
        if std::mem::take(&mut self.release) || self.waiting_for_change.is_some() {
            return 0;
        }
        let Some(target) = self.click.or(self.hovered) else {
            return 0;
        };
        if let Some(button) = layout.prompt(target) {
            if self.click.take().is_some() {
                self.release = true;
                return button as u16;
            }
            return 0;
        }
        let Some(index) = layout.rows.iter().position(|label| label.id == target) else {
            return 0;
        };
        if index != layout.selected {
            self.waiting_for_change = Some(layout.selected);
            self.release = true;
            return if index < layout.selected {
                Button::Up
            } else {
                Button::Down
            } as u16;
        }
        if self.click.take().is_some() {
            self.release = true;
            return Button::Cross as u16;
        }
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::layout::{Bounds, Label, Role};
    fn list(selected: usize) -> Layout {
        let labels = [0.2, 0.5, 0.55, 0.6]
            .into_iter()
            .enumerate()
            .map(|(i, y)| Label {
                id: i as u32,
                role: Role::Row(i == selected),
                bounds: Bounds::between([0.4, y], [0.6, y + 0.04]),
            })
            .collect::<Vec<_>>();
        Layout::collect(&labels)
    }
    #[test]
    fn hover_and_fast_click_wait_for_native_focus() {
        let mut p = Pointer::default();
        let first = list(1);
        let second = list(2);
        let third = list(3);
        assert_eq!(first.hit([0.5, 0.22]), None);
        let hit = first.hit([0.5, 0.62]);
        p.event(hit, 0);
        assert_eq!(p.read(&first), 64);
        p.event(hit, 1);
        p.event(hit, 2);
        for _ in 0..3 {
            assert_eq!(p.read(&first), 0);
        }
        p.update(&first, &second);
        assert_eq!(p.read(&second), 64);
        p.update(&second, &third);
        assert_eq!(p.read(&third), 0);
        assert_eq!(p.read(&third), 16384);
        assert_eq!(p.read(&third), 0);
        assert_eq!(p.read(&third), 0);
    }
    #[test]
    fn leaving_after_release_keeps_only_the_completed_click() {
        let mut pointer = Pointer::default();
        let layout = list(1);
        pointer.event(Some(1), 1);
        pointer.leave();
        pointer.event(Some(1), 2);
        assert_eq!(pointer.read(&layout), 0);

        pointer.event(Some(2), 1);
        pointer.event(Some(2), 2);
        pointer.leave();
        assert_eq!(pointer.read(&layout), Button::Down as u16);
        let focused = list(2);
        pointer.update(&layout, &focused);
        assert_eq!(pointer.read(&focused), 0);
        assert_eq!(pointer.read(&focused), Button::Cross as u16);
        assert_eq!(pointer.read(&focused), 0);
    }

    #[test]
    fn drag_off_and_screen_changes_cancel_activation() {
        let layout = list(1);
        let mut p = Pointer::default();
        p.event(Some(1), 1);
        p.event(None, 2);
        assert_eq!(p.read(&layout), 0);
        p.event(Some(1), 1);
        p.event(Some(1), 2);
        p.update(&layout, &Layout::default());
        assert_eq!(p.read(&layout), 0);
    }
}
