//! Display edits stay local to this page until Apply. Esc discards the draft.
use super::{Button, Cue, Input, Item, Navigation};
use crate::display::Control;

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub(in super::super) enum OutputTab {
    #[default]
    Graphics,
    Display,
}

impl OutputTab {
    pub(super) fn initial(input: &Input) -> Self {
        if Self::Graphics.controls(input).is_empty() {
            Self::Display
        } else {
            Self::Graphics
        }
    }

    pub(super) fn controls(self, input: &Input) -> &'static [Control] {
        if let Some(limit) = input.display.vulkan_max_anisotropy {
            return match self {
                Self::Graphics if limit < 4 => &[],
                Self::Graphics => &[Control::Anisotropy],
                Self::Display => &[Control::FrameLimit, Control::ShowPerformance],
            };
        }
        match self {
            Self::Graphics => &[
                Control::SceneQuality,
                Control::AntiAliasing,
                Control::SceneResolution,
                Control::Reconstruction,
                Control::ScalingProfile,
                Control::Anisotropy,
                Control::EnhancedFocus,
                Control::SmoothGradients,
            ],
            Self::Display => &[
                Control::Mode,
                Control::Resolution,
                Control::Hdr,
                Control::Vsync,
                Control::FrameLimit,
                Control::ShowPerformance,
            ],
        }
    }
}

impl Navigation {
    /// A shortcut can change the panel while another setting is being edited.
    pub fn sync_panel(&mut self, visible: bool) {
        if self.in_display() && self.applied_panel != visible {
            self.applied_panel = visible;
            self.output.show_performance = visible;
            if let Some(snapshot) = &mut self.editing_output {
                snapshot.show_performance = visible;
            }
        }
    }

    pub fn in_display(&self) -> bool {
        matches!(
            self.selected,
            Some(Item::Output(_) | Item::OutputTab(_) | Item::Decision(_))
        )
    }

    pub(super) fn display_rows(&self, input: &Input) -> Vec<(Item, String)> {
        let labels = &input.labels;
        if self.review_seconds.is_some() {
            return self.confirmation_rows(labels);
        }
        let save = if input.display.failed {
            &labels.pc_display_error
        } else if !input.display.scene_resolution_locked
            && self.output.scene_resolution != input.display.active_scene_resolution
        {
            if self.output == input.display.current {
                &labels.pc_restart_pending
            } else {
                &labels.pc_save_restart
            }
        } else if input.display.saved && self.output == input.display.current {
            &labels.pc_display_saved
        } else {
            &labels.pc_apply_profile
        };
        let mut rows = Vec::new();
        if OutputTab::initial(input) == OutputTab::Graphics {
            rows.push((
                Item::OutputTab(OutputTab::Graphics),
                labels.pc_graphics_tab.to_string(),
            ));
            rows.push((
                Item::OutputTab(OutputTab::Display),
                labels.pc_display_tab.to_string(),
            ));
        }
        let controls = self.output_tab.controls(input);
        for control in controls.iter().copied().chain([Control::Apply]) {
            if control == Control::SceneResolution && input.display.scene_resolution_locked {
                continue;
            }
            if matches!(control, Control::Reconstruction | Control::ScalingProfile)
                && input.display.reconstruction_support == 0
            {
                continue;
            }
            if control == Control::ScalingProfile
                && self.output.reconstruction == crate::display::Reconstruction::Off
            {
                continue;
            }
            let caption = match control {
                Control::ScalingProfile => labels.pc_scaling_profile.as_ref(),
                Control::Mode => labels.pc_mode.as_ref(),
                Control::Resolution => labels.pc_resolution.as_ref(),
                Control::SceneResolution => labels.pc_scene_resolution.as_ref(),
                Control::SceneQuality => labels.pc_scene_quality.as_ref(),
                Control::Reconstruction => labels.pc_reconstruction.as_ref(),
                Control::AntiAliasing => labels.pc_anti_aliasing.as_ref(),
                Control::Anisotropy => labels.pc_anisotropy.as_ref(),
                Control::EnhancedFocus => labels.pc_depth_of_field.as_ref(),
                Control::SmoothGradients => labels.pc_smooth_gradients.as_ref(),
                Control::Hdr => "HDR",
                Control::Vsync => labels.pc_vsync.as_ref(),
                Control::FrameLimit => labels.pc_frame_limit.as_ref(),
                Control::ShowPerformance => labels.pc_show_performance.as_ref(),
                Control::Apply => save.as_ref(),
            };
            rows.push((Item::Output(control), caption.to_owned()));
        }
        rows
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
        if control.selector().is_some() {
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
            if control == Control::Apply {
                self.watching_output = input.display.preview_active();
            }
        }
    }

    pub(super) fn navigate_display(&mut self, input: &mut Input, edge: u16, items: &[Item]) {
        let pressed = |button: Button| edge & button as u16 != 0;
        let on_tab = matches!(self.selected, Some(Item::OutputTab(_)));
        let has_tabs = items.contains(&Item::OutputTab(OutputTab::Graphics));
        if has_tabs && self.editing_output.is_none() {
            let destination = if pressed(Button::LeftBumper) || (on_tab && pressed(Button::Left)) {
                Some(OutputTab::Graphics)
            } else if pressed(Button::RightBumper) || (on_tab && pressed(Button::Right)) {
                Some(OutputTab::Display)
            } else {
                None
            };
            if let Some(tab) = destination {
                self.output_tab = tab;
                self.focus(input, Some(Item::OutputTab(tab)));
                return;
            }
        }
        if on_tab && pressed(Button::Down) {
            self.focus(
                input,
                Some(Item::Output(self.output_tab.controls(input)[0])),
            );
            return;
        }
        let Some(Item::Output(control)) = self.selected else {
            return;
        };
        if pressed(Button::Up)
            && self.editing_output.is_none()
            && has_tabs
            && control == self.output_tab.controls(input)[0]
        {
            self.focus(input, Some(Item::OutputTab(self.output_tab)));
            return;
        }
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
