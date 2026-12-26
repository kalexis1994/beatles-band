//! Shared commands extend the native help bar. Keyboard and gamepad glyphs
//! follow the lineup and stay visible when players alternate inputs.
use super::{Target, View, artwork::text};
use crate::ui_locale::Labels;
use input_prompts::{
    controls::Device,
    glyphs::{Glyph, key, xbox},
    symbols::playstation,
};

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
struct Sources {
    keyboard: bool,
    xbox: bool,
    dualsense: bool,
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
    command: Command,
    pub action: Option<Target>,
    x: usize,
    sources: Sources,
}

impl View {
    pub(super) fn footer(self) -> Vec<Prompt> {
        let mut active = Sources::default();
        let mut idle = Sources::default();
        for (port, source) in self.profiles.into_iter().enumerate() {
            let Some(source) = source else { continue };
            if self.tokens[port].is_some() {
                active.include(source);
            } else {
                idle.include(source);
            }
        }
        let (command, sources) = if idle == Sources::default() {
            (Command::Move, active)
        } else {
            (Command::Join, idle)
        };
        let mut commands = vec![Prompt {
            command,
            action: None,
            x: 400,
            sources,
        }];
        if let Some(leader) = self.leader {
            commands.push(Prompt {
                command: Command::Confirm,
                action: active.keyboard.then_some(Target::Confirm),
                x: 1180,
                sources: active,
            });
            if self.can_start
                && let Some(source) = self.profiles[leader]
            {
                let mut sources = Sources::default();
                sources.include(source);
                commands.push(Prompt {
                    command: Command::Continue,
                    action: sources.keyboard.then_some(Target::Start),
                    x: 1460,
                    sources,
                });
            }
        }
        commands
    }
}

impl Prompt {
    const CENTER: usize = 953;
    pub fn contains(&self, x: f32, y: f32) -> bool {
        (self.x as f32 - x).abs() < 130. && (Self::CENTER as f32 - y).abs() < 21.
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
        let width = icons.iter().map(|g| g.width as usize / 2).sum::<usize>();
        let label_width = name.chars().count() * 14;
        let mut left = self.x.saturating_sub((width + 12 + label_width) / 2);
        let mut out = String::new();
        for icon in icons {
            out += &format!(
                r#"<g transform="translate({left} {}) scale(0.5)">{}</g>"#,
                Self::CENTER - 16,
                icon.paths
            );
            left += icon.width as usize / 2;
        }
        out += &text(
            left + 12 + label_width / 2,
            Self::CENTER + 8,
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
