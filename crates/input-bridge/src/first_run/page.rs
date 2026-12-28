//! Positions are multiples of the source button's text height, relative
//! to its local origin. Only the guest's projected text is interactive.
use super::form::{Control, Notice, View};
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
        if self.editing_name() {
            Control::Name
        } else {
            self.hover.unwrap_or(self.focus)
        }
    }

    pub(crate) fn lines(self) -> Vec<Line> {
        use Control::*;
        let labels = Labels::new(LocaleSource {
            language: self.language.symbol(),
            ..Default::default()
        });
        let mut lines = Vec::new();
        let group = |control| match control {
            Previous | Next | LanguageValue => Language,
            NameValue => Name,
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
        let mut name = self.name().to_owned();
        if self.editing_name() {
            name.insert(self.caret, '|');
        } else if name.is_empty() {
            name.push_str("---");
        }
        if !self.in_settings() {
            add(&labels.pc_profile, 0., 4.25, None);
        }
        add(&labels.pc_language, -4.6, 2.72, Some(Language));
        add("<", 0., 2.72, Some(Previous));
        add(self.language.name(), 4.1, 2.72, Some(LanguageValue));
        add(">", 8.2, 2.72, Some(Next));
        add(&labels.pc_name, -4.6, 1.45, Some(Name));
        add(&name, 4.1, 1.45, Some(NameValue));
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
            if self.in_settings() {
                &labels.pc_apply_profile
            } else {
                &labels.matchmaker_continue
            },
            0.,
            -0.85,
            Some(Save),
        );
        lines
    }
}
