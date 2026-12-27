//! Positions are multiples of the source button's text height, relative
//! to its local origin. Only the guest's projected text is interactive.
use super::form::{COLUMNS, Control, KEYS, Notice, View};
use crate::ui_locale::{Labels, LocaleSource};

pub(crate) struct Line {
    pub text: String,
    pub column: f32,
    pub row: f32,
    pub action: Option<Control>,
    pub focused: bool,
}

impl View {
    pub(crate) fn selection(self) -> Control {
        self.hover.unwrap_or(self.focus)
    }

    pub(crate) fn lines(self) -> Vec<Line> {
        use Control::*;
        let labels = Labels::new(LocaleSource {
            language: self.language.symbol(),
            ..Default::default()
        });
        let mut lines = Vec::new();
        let group = |control| match control {
            Previous | Next => Language,
            other => other,
        };
        let mut add = |text: &str, column, row, action: Option<Control>| {
            lines.push(Line {
                text: text.to_owned(),
                column,
                row,
                action,
                focused: action.is_some_and(|c| group(c) == group(self.selection())),
            });
        };
        let name = if self.name().is_empty() {
            "---"
        } else {
            self.name()
        };
        if self.draft.is_some() {
            let heading = if self.notice == Some(Notice::Full) {
                &*labels.pc_name_limit
            } else {
                name
            };
            add(heading, 0., 4.65, None);
            for (index, &key) in KEYS.iter().enumerate() {
                let character = if self.capitals {
                    key.to_ascii_uppercase()
                } else {
                    key
                };
                let x = (index % COLUMNS) as f32 - (COLUMNS - 1) as f32 * 0.5;
                let row = 3.55 - (index / COLUMNS) as f32;
                add(
                    &(character as char).to_string(),
                    x * 1.75,
                    row,
                    Some(Key(index)),
                );
            }
            add(&labels.pc_cancel, -4., -0.65, Some(Cancel));
            add(&labels.pc_done, 4., -0.65, Some(Done));
            return lines;
        }
        add(&labels.pc_profile, 0., 4.25, None);
        add(&labels.pc_language, -4.6, 2.72, Some(Language));
        add("<", 0., 2.72, Some(Previous));
        add(self.language.name(), 4.1, 2.72, Some(Next));
        add(">", 8.2, 2.72, Some(Next));
        add(&labels.pc_name, -4.6, 1.45, Some(Name));
        add(name, 4.1, 1.45, Some(Name));
        let message = match self.notice {
            Some(Notice::InvalidName) => Some(&labels.pc_missing_name),
            Some(Notice::Full) => Some(&labels.pc_name_limit),
            Some(Notice::WriteFailed) => Some(&labels.pc_write_failed),
            Some(Notice::RestartFailed) => Some(&labels.pc_restart_failed),
            None if self.language != self.original => Some(&labels.pc_restart),
            None => None,
        };
        if let Some(message) = message {
            add(message, 0., 0.3, None);
        }
        add(
            &labels.matchmaker_continue,
            0.,
            if message.is_some() { -0.85 } else { 0. },
            Some(Save),
        );
        lines
    }
}
