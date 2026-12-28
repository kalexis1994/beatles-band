//! Device-local bindings. A route selects the instrument bank for a channel.
//! Menu navigation and instrument actions can share the same physical pad.
use crate::{instrument_bindings::InstrumentKeys, keyboard_settings::Column, ui_locale::Labels};
use input_prompts::controls::Button;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Trigger {
    Note(u8),
    Control(u8),
}

impl Trigger {
    pub fn glyph_code(self) -> u16 {
        match self {
            Self::Note(n) => u16::from(n) + 1,
            Self::Control(n) => u16::from(n) + 129,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum Bank {
    General,
    Strings,
    Drums,
}

const MENU: [Button; 8] = [
    Button::Start,
    Button::Select,
    Button::Cross,
    Button::Circle,
    Button::Up,
    Button::Down,
    Button::Left,
    Button::Right,
];

impl Bank {
    pub const ALL: [Self; 3] = [Self::General, Self::Strings, Self::Drums];

    pub fn title(self, labels: &Labels) -> &str {
        match self {
            Self::General => &labels.pc_midi_general,
            Self::Strings => &labels.pc_strings,
            Self::Drums => &labels.drum,
        }
    }

    pub fn captions(self, labels: &Labels) -> Vec<&str> {
        match self {
            Self::General => vec![
                &labels.pc_midi_start,
                &labels.pc_midi_select,
                &labels.pc_midi_accept,
                &labels.pc_midi_back,
                &labels.pc_midi_up,
                &labels.pc_midi_down,
                &labels.pc_midi_left,
                &labels.pc_midi_right,
            ],
            Self::Strings => InstrumentKeys::Strings.captions(labels),
            Self::Drums => InstrumentKeys::Drums.captions(labels),
        }
    }

    pub fn button(self, row: usize) -> Option<Button> {
        match self {
            Self::General => MENU.get(row).copied(),
            Self::Strings => InstrumentKeys::Strings.button(row),
            Self::Drums => InstrumentKeys::Drums.button(row),
        }
    }
}

type Pair = [Option<Trigger>; 2];

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bindings {
    general: [Pair; MENU.len()],
    strings: [Pair; 8],
    drums: [Pair; 5],
}

impl Bindings {
    pub const COUNT: usize = MENU.len() + 8 + 5;

    pub fn rows(&self, bank: Bank) -> &[Pair] {
        match bank {
            Bank::General => &self.general,
            Bank::Strings => &self.strings,
            Bank::Drums => &self.drums,
        }
    }

    pub fn valid(&self) -> bool {
        Bank::ALL.into_iter().all(|bank| {
            let mut seen = std::collections::BTreeSet::new();
            self.rows(bank).iter().flatten().flatten().all(|&key| {
                matches!(key, Trigger::Note(0..=127) | Trigger::Control(0..=119))
                    && seen.insert(key)
            })
        })
    }

    /// Repeating a binding clears it. Moving an existing binding swaps the cells.
    pub fn learn(&mut self, bank: Bank, row: usize, column: Column, key: Trigger) -> bool {
        let rows: &mut [Pair] = match bank {
            Bank::General => &mut self.general,
            Bank::Strings => &mut self.strings,
            Bank::Drums => &mut self.drums,
        };
        let column = column as usize;
        let Some(previous) = rows.get(row).map(|pair| pair[column]) else {
            return false;
        };
        if previous == Some(key) {
            rows[row][column] = None;
        } else {
            if let Some(old) = rows.iter_mut().flatten().find(|cell| **cell == Some(key)) {
                *old = previous;
            }
            rows[row][column] = Some(key);
        }
        true
    }

    pub fn button(&self, bank: Bank, key: Trigger) -> Option<Button> {
        let row = self
            .rows(bank)
            .iter()
            .position(|pair| pair.contains(&Some(key)))?;
        bank.button(row)
    }
}
