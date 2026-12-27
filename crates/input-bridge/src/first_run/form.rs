use super::profile::{Language, NAME_BYTES, Profile, allowed};
use input_prompts::controls::Button;

pub(super) const KEYS: &[u8; 40] = b"1234567890qwertyuiopasdfghjkl-^zxcvbnm_<";
pub(super) const COLUMNS: usize = 10;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Control {
    Previous,
    Language,
    Next,
    Name,
    Key(usize),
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
pub(crate) struct View {
    pub(super) language: Language,
    pub(super) original: Language,
    pub(super) focus: Control,
    pub(super) hover: Option<Control>,
    pub(super) capitals: bool,
    pub(super) notice: Option<Notice>,
    pub(super) draft: Option<[u8; NAME_BYTES]>,
    name: [u8; NAME_BYTES],
}

impl View {
    pub(super) fn new(language: Language) -> Self {
        Self {
            language,
            original: language,
            focus: Control::Language,
            hover: None,
            capitals: true,
            notice: None,
            draft: None,
            name: [0; NAME_BYTES],
        }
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
        let start = self.name().len();
        let Some(bytes) = self.name.get_mut(start..start + character.len_utf8()) else {
            self.notice = Some(Notice::Full);
            return;
        };
        character.encode_utf8(bytes);
        self.notice = None;
    }

    pub(super) fn erase(&mut self) {
        if let Some((start, _)) = self.name().char_indices().next_back() {
            self.name[start..].fill(0);
        }
        self.notice = None;
    }

    pub(super) fn activate(&mut self, control: Control) -> bool {
        self.notice = None;
        self.hover = None;
        match control {
            Control::Previous | Control::Next => {
                self.focus = Control::Language;
                self.language = self.language.cycle(control == Control::Next);
            }
            Control::Language => self.focus = Control::Name,
            Control::Name => {
                self.draft = Some(self.name);
                self.focus = Control::Key(COLUMNS);
            }
            Control::Done | Control::Cancel => {
                if let Some(previous) = self.draft.take()
                    && control == Control::Cancel
                {
                    self.name = previous;
                }
                self.focus = Control::Name;
            }
            Control::Key(index) => {
                self.focus = control;
                match KEYS[index] {
                    b'^' => self.capitals = !self.capitals,
                    b'<' => self.erase(),
                    byte => {
                        self.append(if self.capitals {
                            byte.to_ascii_uppercase()
                        } else {
                            byte
                        } as char);
                        if byte.is_ascii_alphabetic() {
                            self.capitals = false;
                        }
                    }
                }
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
        if pressed(Button::Left) || pressed(Button::Right) {
            let right = pressed(Button::Right);
            match self.focus {
                Language => self.language = self.language.cycle(right),
                Done => self.focus = Cancel,
                Cancel => self.focus = Done,
                Key(index) => {
                    let step = if right { 1 } else { COLUMNS - 1 };
                    self.focus = Key(index / COLUMNS * COLUMNS + (index + step) % COLUMNS);
                }
                _ => {}
            }
        } else if pressed(Button::Up) {
            self.focus = match self.focus {
                Key(i) if i >= COLUMNS => Key(i - COLUMNS),
                Key(_) => self.focus,
                Done => Key(KEYS.len() - 3),
                Cancel => Key(KEYS.len() - COLUMNS + 2),
                Save => Name,
                _ => Language,
            };
        } else if pressed(Button::Down) {
            self.focus = match self.focus {
                Language | Previous | Next => Name,
                Name | Save => Save,
                Key(i) if i + COLUMNS < KEYS.len() => Key(i + COLUMNS),
                Key(i) if i % COLUMNS < COLUMNS / 2 => Cancel,
                _ => Done,
            };
        }
        false
    }
}
