//! Shared commands extend the native help bar. Keyboard and gamepad glyphs
//! follow the lineup and stay visible when players alternate inputs.
use super::{Target, View, artwork::text};
use crate::ui_locale::Labels;
use input_prompts::{
    controls::Device,
    glyphs::{Glyph, key, xbox},
    symbols::playstation,
};
use std::num::NonZeroU16;

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
struct Sources {
    keyboard: bool,
    xbox: bool,
    dualsense: bool,
    hints: [Option<MenuHints>; super::PORT_COUNT],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct MenuHints {
    pub number: std::num::NonZeroUsize,
    pub(crate) start: Option<NonZeroU16>,
    confirm: Option<NonZeroU16>,
    directions: [Option<NonZeroU16>; 2],
}

impl MenuHints {
    pub fn new(
        number: usize,
        hint: impl Fn(input_prompts::controls::Button) -> Option<u16>,
    ) -> Self {
        use input_prompts::controls::Button;
        let trigger = |button| hint(button).and_then(NonZeroU16::new);
        Self {
            number: std::num::NonZeroUsize::new(number).unwrap_or(std::num::NonZeroUsize::MIN),
            start: trigger(Button::Start),
            confirm: trigger(Button::Cross),
            directions: [trigger(Button::Left), trigger(Button::Right)],
        }
    }
}

impl Sources {
    fn include(&mut self, source: Device) {
        match source {
            Device::Keyboard | Device::Mouse => self.keyboard = true,
            Device::Xbox => self.xbox = true,
            Device::DualSense => self.dualsense = true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Command {
    Join,
    Move,
    Confirm,
    Continue,
}

pub(super) struct Prompt {
    y: usize,
    command: Command,
    pub action: Option<Target>,
    x: usize,
    sources: Sources,
}

// Project the native Back prompt into the same canvas used by the selector.
// Screens without a published help row use the selector's bottom padding.
pub(super) fn center(native_y: Option<f32>) -> u16 {
    native_y
        .map(|y| y * 1080. - super::TOP as f32)
        .filter(|y| (21.0..=super::HEIGHT as f32 - 21.).contains(y))
        .map_or(super::HEIGHT as u16 - 46, |y| y.round() as u16)
}

impl View {
    pub(super) fn footer(self) -> Vec<Prompt> {
        let mut active = Sources::default();
        let mut idle = Sources::default();
        for (port, source) in self.profiles.into_iter().enumerate() {
            let group = if self.tokens[port].is_some() {
                &mut active
            } else {
                &mut idle
            };
            if let Some(source) = source {
                group.include(source);
            }
            // Preserve port order even when another player moves or confirms.
            group.hints[port] = self.hints[port];
        }
        let show_directions = !self.can_start
            && active
                .hints
                .iter()
                .flatten()
                .any(|hints| hints.directions.iter().all(Option::is_some));
        let (command, sources) = if idle == Sources::default() || show_directions {
            (Command::Move, active)
        } else {
            (Command::Join, idle)
        };
        let mut commands = vec![Prompt {
            command,
            action: None,
            x: 400,
            y: self.footer_center.into(),
            sources,
        }];
        if let Some(leader) = self.leader {
            // A four-pad kit reuses Confirm to continue after admission.
            if self.can_start && self.hints[leader].is_some_and(|hints| hints.start.is_none()) {
                active.hints[leader] = None;
            }
            if active != Sources::default() {
                commands.push(Prompt {
                    command: Command::Confirm,
                    action: active.keyboard.then_some(Target::Confirm),
                    x: 1180,
                    y: self.footer_center.into(),
                    sources: active,
                });
            }
            if self.can_start {
                let mut sources = Sources::default();
                sources.hints[leader] = self.hints[leader];
                if let Some(source) = self.profiles[leader] {
                    sources.include(source);
                }
                commands.push(Prompt {
                    command: Command::Continue,
                    action: sources.keyboard.then_some(Target::Start),
                    x: 1460,
                    y: self.footer_center.into(),
                    sources,
                });
            }
        }
        commands
    }
}

impl Prompt {
    pub fn contains(&self, x: f32, y: f32) -> bool {
        (self.x as f32 - x).abs() < 130. && (self.y as f32 - y).abs() < 21.
    }

    fn icons(&self) -> Vec<Glyph> {
        let mut icons = Vec::new();
        if self.sources.keyboard {
            match self.command {
                Command::Join => icons.extend([key("F1"), key("ENTER")]),
                Command::Move => icons.extend([key("LEFT"), key("RIGHT")]),
                Command::Confirm => icons.push(key("ENTER")),
                Command::Continue => icons.push(key("SPACE")),
            }
        }
        let both = self.sources.xbox && self.sources.dualsense;
        if self.sources.xbox {
            match self.command {
                Command::Join if !both => icons.extend([xbox("A"), xbox("MENU")]),
                Command::Move => icons.push(xbox("DPAD")),
                Command::Confirm | Command::Join => icons.push(xbox("A")),
                Command::Continue => icons.push(xbox("MENU")),
            }
        }
        if self.sources.dualsense {
            match self.command {
                Command::Join if !both => {
                    icons.extend([playstation("CROSS"), playstation("OPTIONS")])
                }
                Command::Move if !both => icons.push(xbox("DPAD")),
                Command::Move => {}
                Command::Confirm | Command::Join => icons.push(playstation("CROSS")),
                Command::Continue => icons.push(playstation("OPTIONS")),
            }
        }
        let mut shown = Vec::new();
        for hints in self.sources.hints.iter().flatten() {
            let codes = match self.command {
                Command::Join => [hints.confirm.or(hints.start), None],
                Command::Move => hints.directions,
                Command::Confirm => [hints.confirm, None],
                Command::Continue => [hints.start.or(hints.confirm), None],
            };
            if shown.contains(&codes) {
                continue;
            }
            shown.push(codes);
            icons.extend(
                codes
                    .into_iter()
                    .flatten()
                    .map(NonZeroU16::get)
                    .filter_map(crate::instrument_menu::glyph),
            );
        }
        icons
    }

    pub fn svg(&self, labels: &Labels, hover: Option<Target>) -> String {
        let name = match self.command {
            Command::Join => &labels.matchmaker_join_in,
            Command::Confirm => &labels.helpbar_confirm,
            Command::Continue => &labels.matchmaker_continue,
            Command::Move => &labels.pc_move,
        };
        let color = if self.action.is_some() && self.action == hover {
            "#ffd657"
        } else {
            "#eeeae0"
        };
        let icons = self.icons();
        let natural_width = icons.iter().map(|g| g.width as usize).sum::<usize>();
        let scale = (192.0_f32 / natural_width.max(1) as f32).min(0.5);
        let width = (natural_width as f32 * scale).round() as usize;
        let label_width = name.chars().count() * 14;
        let mut left = self.x.saturating_sub((width + 12 + label_width) / 2) as f32;
        let mut out = String::new();
        for icon in icons {
            out += &format!(
                r#"<g transform="translate({left} {}) scale({scale})">{}</g>"#,
                self.y as f32 - 32.0 * scale,
                icon.paths
            );
            left += icon.width as f32 * scale;
        }
        out += &text(
            left.round() as usize + 12 + label_width / 2,
            self.y + 8,
            20,
            color,
            name,
        );
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        controller_profiles::Family,
        local_lobby::{LocalLobby, Observation},
    };
    use band_lobby::DeviceKind;
    use input_prompts::{controls::Button, device_icons::DeviceIcon};

    #[test]
    fn midi_leader_can_see_the_learned_start_trigger() {
        use crate::{
            keyboard_settings::Column,
            midi_bindings::{Bank, Trigger},
            midi_profiles::{Assignment, Profile},
        };
        let mut lobby = LocalLobby::default();
        let mut profile = Profile {
            all: Assignment::Guitar,
            ..Default::default()
        };
        profile
            .bindings
            .learn(Bank::General, 0, Column::Alternate, Trigger::Control(64));
        lobby.midi_connection(1, "keys".into(), profile, 3);
        lobby.observe(Observation::LocalMenu);
        lobby.anchors = Some([[0.25, 0.21], [0.42, 0.21], [0.59, 0.21], [0.76, 0.21]]);
        lobby.observe(Observation::Lobby([None; 4]));
        lobby.route(1, 0);
        lobby.route(1, Button::Start as u16);
        let mut view = lobby.view().unwrap();
        assert_eq!(view.hints[1].unwrap().number.get(), 3);
        assert_eq!(view.tokens[1].unwrap().icon, DeviceIcon::Midi);
        view.can_start = true;
        let prompts = view.footer();
        assert_eq!(
            prompts[2].icons()[0].paths,
            input_prompts::glyphs::midi(193).paths
        );
        assert_eq!(prompts[2].action, None);
    }
    #[test]
    fn idle_keyboard_does_not_hide_the_pad_pair_or_duplicate_the_ready_command() {
        use crate::{
            keyboard_settings::Column,
            midi_bindings::{Bank, Trigger},
            midi_profiles::{Assignment, Profile},
        };
        let mut lobby = LocalLobby::default();
        let mut profile = Profile {
            all: Assignment::Drums,
            ..Default::default()
        };
        for row in 0..4 {
            profile.bindings.learn(
                Bank::Drums,
                row,
                Column::Primary,
                Trigger::Note(40 + row as u8),
            );
        }
        lobby.midi_connection(1, "kit".into(), profile, 1);
        lobby.observe(Observation::LocalMenu);
        lobby.anchors = Some([[0.25, 0.21], [0.42, 0.21], [0.59, 0.21], [0.76, 0.21]]);
        lobby.observe(Observation::Lobby([None; 4]));
        lobby.route(1, 0);
        lobby.route(1, Button::Cross as u16);
        let mut view = lobby.view().unwrap();
        let prompts = view.footer();
        assert!(matches!(prompts[0].command, Command::Move));
        assert_eq!(prompts[0].icons().len(), 2);
        view.can_start = true;
        let ready = view.footer();
        assert_eq!(ready.len(), 2);
        assert!(matches!(ready[1].command, Command::Continue));
        assert_eq!(ready[1].icons()[0].paths, prompts[1].icons()[0].paths);
    }

    #[test]
    fn drum_receiver_joins_only_on_request_and_releases_its_icon_when_removed() {
        let mut lobby = LocalLobby::default();
        lobby.connection(1, Some(DeviceKind::Drums));
        lobby.profiles.drums[1] = Some([false, false, true]);
        lobby.observe(Observation::LocalMenu);
        lobby.anchors = Some([[0.25, 0.21], [0.42, 0.21], [0.59, 0.21], [0.76, 0.21]]);
        lobby.observe(Observation::Lobby([None; 4]));
        lobby.route(1, 0);
        assert!(lobby.view().unwrap().tokens[1].is_none());
        lobby.route(1, Button::Start as u16);
        lobby.route(1, 0);
        let token = lobby.view().unwrap().tokens[1].unwrap();
        assert_eq!(token.icon, DeviceIcon::Drums);
        assert_eq!(token.role, band_lobby::PerformanceRole::Drums);
        lobby.profiles.disconnect(1);
        lobby.connection(1, None);
        lobby.connection(1, Some(DeviceKind::Gamepad));
        assert_ne!(lobby.profiles.icon(1), DeviceIcon::Drums);
    }

    #[test]
    fn two_guitars_preserve_both_legends_and_their_individual_markers() {
        use input_prompts::guitar::Style;
        let mut lobby = LocalLobby::default();
        for (port, style) in [(1, Style::RockBand), (2, Style::Live)] {
            lobby.connection(port, Some(DeviceKind::Guitar));
            lobby.profiles.guitars[port] = Some(style);
        }
        lobby.observe(Observation::LocalMenu);
        lobby.anchors = Some([[0.25, 0.21], [0.42, 0.21], [0.59, 0.21], [0.76, 0.21]]);
        lobby.observe(Observation::Lobby([None; 4]));
        for port in [1, 2] {
            lobby.route(port, 0);
            lobby.route(port, Button::Start as u16);
            lobby.route(port, 0);
        }
        let view = lobby.view().unwrap();
        let confirm = view.footer()[1].icons();
        assert_eq!(confirm.len(), 2);
        for (index, style) in [Style::RockBand, Style::Live].into_iter().enumerate() {
            assert_eq!(
                view.tokens[index + 1].unwrap().icon,
                DeviceIcon::Guitar(style)
            );
            assert_eq!(
                confirm[index].paths,
                input_prompts::guitar::glyph(style.code(0).unwrap())
                    .unwrap()
                    .paths
            );
        }
        assert_eq!(view.footer()[0].icons().len(), 4);
    }

    #[test]
    fn mixed_players_keep_their_own_icons_and_only_the_leader_can_continue() {
        let mut lobby = LocalLobby::default();
        for port in 0..4 {
            lobby.connection(
                port,
                Some(if port == 0 {
                    DeviceKind::KeyboardMouse
                } else {
                    DeviceKind::Gamepad
                }),
            );
        }
        lobby.profiles.identify(2, Family::DualSense);
        lobby.observe(Observation::LocalMenu);
        lobby.anchors = Some([[0.25, 0.21], [0.42, 0.21], [0.59, 0.21], [0.76, 0.21]]);
        lobby.observe(Observation::Lobby([None; 4]));
        let view = lobby.view().unwrap();
        assert_eq!(view.footer()[0].icons().len(), 4);
        for port in [2, 1, 0, 3] {
            lobby.route(port, 0);
            lobby.route(port, Button::Cross as u16);
            lobby.route(port, 0);
            assert_eq!(lobby.shared_prompts(), Some(Device::DualSense));
        }
        let mut view = lobby.view().unwrap();
        assert_eq!(
            view.tokens.map(|t| t.unwrap().icon),
            [
                DeviceIcon::Keyboard,
                DeviceIcon::Xbox,
                DeviceIcon::DualSense,
                DeviceIcon::Xbox
            ]
        );
        view.can_start = true;
        let prompts = view.footer();
        let confirm = prompts[1].icons();
        assert_eq!(confirm.len(), 3);
        assert_eq!(confirm[1].paths, xbox("A").paths);
        assert_eq!(confirm[2].paths, playstation("CROSS").paths);
        assert_eq!(prompts[2].icons()[0].paths, playstation("OPTIONS").paths);
        assert_eq!(prompts[2].action, None);
        lobby.profiles.identify(2, Family::Xbox);
        assert_eq!(lobby.shared_prompts(), Some(Device::Xbox));
        assert_eq!(lobby.view().unwrap().footer()[1].icons().len(), 2);
    }
}
