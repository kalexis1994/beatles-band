//! Gameplay bindings are scoped by instrument. Columns are interchangeable at play time.
use crate::{desktop::Context, ui_locale::Labels};
use input_prompts::controls::{Button, Device};

#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Column {
    #[default]
    Primary = 0,
    Alternate = 1,
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum InstrumentKeys {
    Strings = 0,
    Drums = 1,
}

impl InstrumentKeys {
    pub fn defaults(self) -> &'static [[u16; 2]] {
        match self {
            Self::Strings => &[
                [112, 86],
                [113, 67],
                [114, 88],
                [115, 90],
                [116, 160],
                [38, 2],
                [40, 1],
                [9, 4],
            ],
            Self::Drums => &[[112, 65], [113, 83], [114, 68], [115, 70], [116, 32]],
        }
    }

    pub fn captions(self, labels: &Labels) -> Vec<&str> {
        match self {
            Self::Strings => vec![
                &labels.pc_green,
                &labels.pc_red,
                &labels.pc_yellow,
                &labels.pc_blue,
                &labels.pc_orange,
                &labels.pc_strum_up,
                &labels.pc_strum_down,
                &labels.pc_beatlemania,
            ],
            Self::Drums => vec![
                &labels.pc_red,
                &labels.pc_yellow,
                &labels.pc_blue,
                &labels.pc_green,
                &labels.pc_kick,
            ],
        }
    }
}

#[derive(Default)]
pub(crate) struct KeyboardSettings {
    strings: Option<Vec<[u16; 2]>>,
    drums: Option<Vec<[u16; 2]>>,
    pub listening: Option<(InstrumentKeys, usize, Column)>,
}

impl KeyboardSettings {
    pub(crate) fn keys(&self, group: InstrumentKeys) -> &[[u16; 2]] {
        match group {
            InstrumentKeys::Strings => &self.strings,
            InstrumentKeys::Drums => &self.drums,
        }
        .as_deref()
        .unwrap_or_else(|| group.defaults())
    }

    pub fn binding(&self, context: Context, key: u16) -> Option<(Device, Button)> {
        let group = match context {
            Context::PlayingGuitar => InstrumentKeys::Strings,
            Context::PlayingDrums => InstrumentKeys::Drums,
            _ => return context.fixed_binding(key),
        };
        let Some(row) = self.keys(group).iter().position(|pair| pair.contains(&key)) else {
            return context.fixed_binding(key);
        };
        use crate::instrument::GuitarAction::*;
        use Button::*;
        let button = match group {
            InstrumentKeys::Strings => [
                Green,
                Red,
                Yellow,
                Blue,
                Orange,
                StrumUp,
                StrumDown,
                Beatlemania,
            ]
            .get(row)?
            .button(),
            InstrumentKeys::Drums => [Circle, Triangle, Square, Cross, LeftBumper]
                .get(row)
                .copied()?,
        };
        let device = if matches!(key, 1 | 2 | 4) {
            Device::Mouse
        } else {
            Device::Keyboard
        };
        Some((device, button))
    }

    fn supported(key: u16) -> bool {
        matches!(key, 1 | 2 | 4 | 9 | 13 | 32 | 37..=40 | 48..=57 | 65..=90 | 112..=123 | 160 | 161)
    }

    pub(crate) fn from_keys(strings: Vec<[u16; 2]>, drums: Vec<[u16; 2]>) -> Option<Self> {
        for (group, keys) in [
            (InstrumentKeys::Strings, &strings),
            (InstrumentKeys::Drums, &drums),
        ] {
            let keys = keys.as_flattened();
            if keys.len() != group.defaults().len() * 2
                || keys
                    .iter()
                    .enumerate()
                    .any(|(i, &k)| !Self::supported(k) || keys[..i].contains(&k))
            {
                return None;
            }
        }
        Some(Self {
            strings: Some(strings),
            drums: Some(drums),
            listening: None,
        })
    }

    pub fn capture(&mut self, key: u16) -> bool {
        let Some((group, index, column)) = self.listening else {
            return false;
        };
        match key {
            27 => {
                self.listening = None;
                return true;
            }
            key if Self::supported(key) => {}
            _ => return true,
        }
        self.listening = None;
        let keys = match group {
            InstrumentKeys::Strings => &mut self.strings,
            InstrumentKeys::Drums => &mut self.drums,
        }
        .get_or_insert_with(|| group.defaults().to_vec());
        let keys = keys.as_flattened_mut();
        let index = index.saturating_mul(2) + column as usize;
        if index >= keys.len() {
            return true;
        }
        if let Some(other) = keys.iter().position(|&assigned| assigned == key) {
            keys.swap(index, other);
        } else {
            keys[index] = key;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn moving_a_mouse_button_swaps_columns_and_releases_the_displaced_key() {
        let mut settings = KeyboardSettings::default();
        let group = InstrumentKeys::Strings;
        settings.listening = Some((group, 0, Column::Primary));
        assert!(settings.capture(1));
        assert_eq!(settings.keys(group)[0], [1, 86]);
        assert_eq!(settings.keys(group)[6], [40, 112]);
        assert!(matches!(
            settings.binding(Context::PlayingGuitar, 1),
            Some((Device::Mouse, Button::Cross))
        ));
        settings.listening = Some((group, 6, Column::Alternate));
        assert!(settings.capture(75));
        assert!(settings.binding(Context::PlayingGuitar, 112).is_none());
        for key in [75, 40, 191] {
            assert!(matches!(
                settings.binding(Context::PlayingGuitar, key),
                Some((Device::Keyboard, Button::Down))
            ));
        }
        assert!(matches!(
            settings.binding(Context::PlayingGuitar, 161),
            Some((Device::Keyboard, Button::Up))
        ));
    }
    #[test]
    fn rebinding_preserves_chords_other_instruments_and_menu_keys() {
        let mut settings = KeyboardSettings {
            listening: Some((InstrumentKeys::Strings, 0, Column::Primary)),
            ..Default::default()
        };
        assert!(settings.capture(113));
        let button = |settings: &KeyboardSettings, context, key| {
            settings.binding(context, key).map(|(_, b)| b as u16)
        };
        assert_eq!(
            button(&settings, Context::PlayingGuitar, 113),
            Some(Button::Cross as u16)
        );
        assert_eq!(
            button(&settings, Context::PlayingGuitar, 112),
            Some(Button::Circle as u16)
        );
        assert_eq!(
            button(&settings, Context::PlayingDrums, 113),
            Some(Button::Triangle as u16)
        );
        settings.listening = Some((InstrumentKeys::Strings, 0, Column::Primary));
        assert!(settings.capture(65));
        assert_eq!(button(&settings, Context::PlayingGuitar, 113), None);
        assert_eq!(
            button(&settings, Context::PlayingGuitar, 65),
            Some(Button::Cross as u16)
        );
        assert_eq!(
            button(&settings, Context::Menu, 65),
            Some(Button::Square as u16)
        );
        assert_eq!(
            button(&settings, Context::PlayingGuitar, 1),
            Some(Button::Down as u16)
        );
        settings.listening = Some((InstrumentKeys::Drums, 0, Column::Primary));
        assert!(settings.capture(27));
        assert_eq!(settings.listening, None);
        assert_eq!(
            button(&settings, Context::PlayingDrums, 112),
            Some(Button::Circle as u16)
        );
    }
}
