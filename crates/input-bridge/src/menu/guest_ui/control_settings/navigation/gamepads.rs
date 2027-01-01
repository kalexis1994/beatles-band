//! Bind editing to a live controller instance, independently of keyboard
//! focus. Subtabs are present only when a choice is possible.
use super::{Input, Item, Navigation, Tab};
use crate::{controller_profiles::Family, local_lobby::PORT_COUNT};

impl Navigation {
    pub(super) fn gamepads(input: &Input) -> Vec<(usize, u32)> {
        (1..PORT_COUNT)
            .filter(|&port| {
                input.lobby.connected(port)
                    && input.lobby.profiles.guitars[port].is_none()
                    && input.lobby.profiles.drums[port].is_none()
            })
            .filter_map(|port| Some((port, input.lobby.profiles.instance(port)?)))
            .collect()
    }

    pub fn family_name(input: &Input, port: usize) -> &'static str {
        match input.lobby.profiles.detected(port) {
            Family::Xbox => "XBOX",
            Family::DualSense => "PLAYSTATION",
        }
    }

    pub fn validate_device(&mut self, input: &mut Input) {
        if self.tab != Tab::Gamepad || !self.in_settings() || self.in_display() || self.in_audio() {
            return;
        }
        let pads = Self::gamepads(input);
        let active = self.edited_pad.filter(|pad| pads.contains(pad));
        if active != self.edited_pad || (active.is_none() && !pads.is_empty()) {
            self.select_gamepad(input, pads.first().copied());
            self.selected = Some(Item::Tab(Tab::Gamepad));
        } else if let Some(Item::Gamepad(port)) = self.selected
            && (pads.len() < 2 || !pads.iter().any(|pad| pad.0 == port))
        {
            self.selected = Some(Item::Tab(Tab::Gamepad));
        }
    }

    fn select_gamepad(&mut self, input: &mut Input, pad: Option<(usize, u32)>) {
        if self.edited_pad != pad {
            input.pad_capture = None;
            input.menu.cancel();
            input.binding_scroll = Default::default();
            self.edited_pad = pad;
            self.first = 0;
        }
    }

    pub(super) fn switch_gamepad(&mut self, input: &mut Input, port: usize) {
        if let Some(pad) = Self::gamepads(input).into_iter().find(|pad| pad.0 == port) {
            self.select_gamepad(input, Some(pad));
            self.focus(input, Some(Item::Gamepad(port)));
        }
    }
}
