use super::profile::{Language, NAME_BYTES, Profile, allowed};
use input_prompts::controls::Button;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Control {
    Instrument,
    Previous,
    Language,
    LanguageValue,
    Next,
    Name,
    NameValue,
    Save,
    Done,
    Cancel,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Notice {
    InvalidName,
    Full,
    WriteFailed,
    RestartFailed,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Edit {
    previous: [u8; NAME_BYTES],
    pub(super) request_keyboard: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct View {
    pub(super) language: Language,
    pub(super) original: Language,
    pub(super) focus: Control,
    pub(super) hover: Option<Control>,
    pub(super) caret: usize,
    pub(super) notice: Option<Notice>,
    pub(super) draft: Option<Edit>,
    pub(super) settings: bool,
    name: [u8; NAME_BYTES],
}

impl View {
    pub(super) fn new(language: Language) -> Self {
        Self {
            language,
            original: language,
            focus: Control::Language,
            hover: None,
            caret: 0,
            notice: None,
            draft: None,
            settings: false,
            name: [0; NAME_BYTES],
        }
    }

    pub(super) fn settings(language: Language, name: &str) -> Self {
        let mut view = Self::new(language);
        for ch in name.chars() {
            view.append(ch);
        }
        view.settings = true;
        view.focus = Control::Instrument;
        view
    }

    pub(super) fn begin_edit(&mut self, request_keyboard: bool) {
        if self.draft.is_none() {
            self.draft = Some(Edit {
                previous: self.name,
                request_keyboard,
            });
            self.caret = self.name().len();
        }
        self.hover = None;
        self.focus = Control::Name;
    }

    pub(crate) fn editing_name(&self) -> bool {
        self.draft.is_some()
    }

    pub(crate) fn in_settings(&self) -> bool {
        self.settings
    }

    pub(super) fn name(&self) -> &str {
        std::str::from_utf8(&self.name)
            .unwrap_or_default()
            .trim_end_matches('\0')
    }

    pub(super) fn profile(&self) -> Profile {
        Profile {
            language: self.language,
            player_name: self.name().trim().to_owned(),
        }
    }

    pub(super) fn append(&mut self, character: char) {
        if !allowed(character) || (character == ' ' && self.name().is_empty()) {
            return;
        }
        let length = self.name().len();
        let size = character.len_utf8();
        if length + size > NAME_BYTES {
            self.notice = Some(Notice::Full);
            return;
        }
        self.name.copy_within(self.caret..length, self.caret + size);
        character.encode_utf8(&mut self.name[self.caret..self.caret + size]);
        self.caret += size;
        self.notice = None;
    }

    fn move_caret(&mut self, right: bool) {
        if right {
            if let Some(ch) = self.name()[self.caret..].chars().next() {
                self.caret += ch.len_utf8();
            }
        } else if let Some(ch) = self.name()[..self.caret].chars().next_back() {
            self.caret -= ch.len_utf8();
        }
    }

    pub(super) fn erase(&mut self) {
        let end = self.caret;
        self.move_caret(false);
        self.name.copy_within(end.., self.caret);
        self.name[NAME_BYTES - (end - self.caret)..].fill(0);
        self.notice = None;
    }

    pub(super) fn activate(&mut self, control: Control) -> bool {
        self.notice = None;
        self.hover = None;
        match control {
            Control::Instrument => self.focus = control,
            Control::Previous | Control::Next | Control::LanguageValue => {
                self.focus = Control::Language;
                self.language = self.language.cycle(control != Control::Previous);
            }
            Control::Language => self.focus = Control::Name,
            Control::Name | Control::NameValue => self.begin_edit(true),
            Control::Done | Control::Cancel => {
                if let Some(edit) = self.draft.take()
                    && control == Control::Cancel
                {
                    self.name = edit.previous;
                }
                self.caret = self.name().len();
                self.focus = Control::Name;
            }
            Control::Save => {
                if self.profile().valid() {
                    return true;
                }
                self.focus = Control::Name;
                self.notice = Some(Notice::InvalidName);
            }
        }
        false
    }

    // Keyboard, mouse and controller actions all target the same controls.
    pub(super) fn navigate(&mut self, buttons: u16) -> bool {
        use Control::*;
        let pressed = |button: Button| buttons & button as u16 != 0;
        self.hover = None;
        if pressed(Button::Start) {
            return self.activate(if self.draft.is_some() { Done } else { Save });
        }
        if pressed(Button::Cross) && self.editing_name() {
            return self.activate(Done);
        }
        if pressed(Button::Cross) {
            return self.activate(self.focus);
        }
        if pressed(Button::Circle) {
            return self.activate(Cancel);
        }
        if pressed(Button::Square) {
            self.erase();
            return false;
        }
        if self.editing_name() {
            if pressed(Button::Left) || pressed(Button::Right) {
                self.move_caret(pressed(Button::Right));
            }
            return false;
        }
        if (pressed(Button::Left) || pressed(Button::Right)) && self.focus == Language {
            self.language = self.language.cycle(pressed(Button::Right));
        } else if pressed(Button::Up) {
            self.focus = match self.focus {
                Save => Name,
                Language if self.in_settings() => Instrument,
                _ => Language,
            };
        } else if pressed(Button::Down) {
            self.focus = match self.focus {
                Instrument => Language,
                Language | Previous | Next => Name,
                _ => Save,
            };
        }
        false
    }
}
