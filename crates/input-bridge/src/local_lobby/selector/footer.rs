//! Shared commands extend the native help bar. Keyboard and gamepad glyphs
//! follow the lineup and stay visible when players alternate inputs.
use super::{Target, View, artwork::text};
use crate::ui_locale::Labels;
use input_prompts::glyphs::{Glyph, key, xbox};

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
    keyboard: bool,
    pad: bool,
}

impl View {
    pub(super) fn footer(self) -> Vec<Prompt> {
        let desktop = self.tokens[0].is_some();
        let pad = self.tokens[1..].iter().any(Option::is_some);
        let mut commands = Vec::new();
        if !desktop || self.idle_gamepad {
            commands.push(Prompt {
                command: Command::Join,
                action: None,
                x: 400,
                keyboard: !desktop,
                pad: self.idle_gamepad,
            });
        } else {
            commands.push(Prompt {
                command: Command::Move,
                action: None,
                x: 400,
                keyboard: desktop,
                pad,
            });
        }
        if self.leader.is_some() {
            commands.push(Prompt {
                command: Command::Confirm,
                action: desktop.then_some(Target::Confirm),
                x: 1180,
                keyboard: desktop,
                pad,
            });
        }
        if self.can_start {
            let keyboard = self.leader == Some(0);
            commands.push(Prompt {
                command: Command::Continue,
                action: keyboard.then_some(Target::Start),
                x: 1460,
                keyboard,
                pad: !keyboard,
            });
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
        if self.keyboard {
            match self.command {
                Command::Join => icons.extend([key("F1"), key("ENTER")]),
                Command::Move => icons.extend([key("LEFT"), key("RIGHT")]),
                Command::Confirm => icons.push(key("ENTER")),
                Command::Continue => icons.push(key("SPACE")),
            }
        }
        if self.pad {
            match self.command {
                Command::Join => icons.extend([xbox("A"), xbox("MENU")]),
                Command::Move => icons.push(xbox("DPAD")),
                Command::Confirm => icons.push(xbox("A")),
                Command::Continue => icons.push(xbox("MENU")),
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
