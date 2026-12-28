//! Display edits stay local to this page until Apply. Esc discards the draft.
use super::{Button, Cue, Input, Item, Navigation};
use crate::display::Control;

impl Navigation {
    pub fn in_display(&self) -> bool {
        matches!(self.selected, Some(Item::Output(_)))
    }

    pub(super) fn display_rows(&self, input: &Input) -> Vec<(Item, String)> {
        let labels = &input.labels;
        let save = if input.display.failed {
            &labels.pc_display_error
        } else if input.display.saved && self.output == input.display.current {
            &labels.pc_display_saved
        } else {
            &labels.pc_apply_profile
        };
        vec![
            (Item::Output(Control::Mode), labels.pc_mode.to_string()),
            (
                Item::Output(Control::Resolution),
                labels.pc_resolution.to_string(),
            ),
            (
                Item::Output(Control::SceneQuality),
                labels.pc_scene_quality.to_string(),
            ),
            (Item::Output(Control::Hdr), "HDR".into()),
            (Item::Output(Control::Vsync), labels.pc_vsync.to_string()),
            (
                Item::Output(Control::UncappedGameplay),
                labels.pc_uncapped_gameplay.to_string(),
            ),
            (Item::Output(Control::Apply), save.to_string()),
        ]
    }

    pub(super) fn cancel_output_edit(&mut self) -> bool {
        if let Some(previous) = self.editing_output.take() {
            self.output = previous;
            return true;
        }
        false
    }

    pub(super) fn activate_output(&mut self, input: &mut Input, control: Control) {
        use super::super::display_page;
        if matches!(
            control,
            Control::Mode | Control::Resolution | Control::SceneQuality
        ) {
            // A pointer can address an arrow directly. Confirm on the caption
            // enters the same value-editing state as the native list selector.
            if let Some(part) = self.arrow.filter(|&id| display_page::is_arrow(id)) {
                input
                    .display
                    .change(&mut self.output, control, display_page::is_forward(part));
            } else if self.editing_output.take().is_none() {
                self.editing_output = Some(self.output);
            }
        } else {
            input.display.change(&mut self.output, control, true);
        }
    }

    pub(super) fn navigate_display(&mut self, input: &mut Input, edge: u16, items: &[Item]) {
        let Some(Item::Output(control)) = self.selected else {
            return;
        };
        let pressed = |button: Button| edge & button as u16 != 0;
        if pressed(Button::Left) || pressed(Button::Right) {
            if control != Control::Apply {
                let before = self.output;
                input
                    .display
                    .change(&mut self.output, control, pressed(Button::Right));
                if self.output != before {
                    self.pending_cue = Some(Cue::Focus);
                }
            }
            return;
        }
        if self.editing_output.is_some() {
            return;
        }
        let Some(index) = items.iter().position(|item| Some(*item) == self.selected) else {
            return;
        };
        let next = if pressed(Button::Down) {
            index + 1
        } else if pressed(Button::Up) {
            index.saturating_sub(1)
        } else {
            return;
        };
        if let Some(item @ Item::Output(_)) = items.get(next) {
            self.focus(input, Some(*item));
        }
    }
}
