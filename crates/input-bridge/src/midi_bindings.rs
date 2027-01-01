//! Device-local bindings. A route selects the instrument bank for a channel.
//! Menu navigation and instrument actions can share the same physical pad.
use crate::drum_surface::DrumSurface;
use crate::midi_motion::{Axis, Travel};
use crate::{instrument_bindings::InstrumentKeys, keyboard_settings::Column, ui_locale::Labels};
use input_prompts::controls::Button;
pub const STRUM_UP: usize = 5;
pub const STRUM_DOWN: usize = 6;
pub const WHAMMY: usize = 8;
const STRINGS: usize = WHAMMY + 1;
mod legacy;
pub(crate) use legacy::StoredBindings;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Trigger {
    Note(u8),
    Control(u8),
    Motion(Axis, Travel),
}

impl Trigger {
    fn conflicts(self, other: Self) -> bool {
        match (self, other) {
            (Self::Motion(a, x), Self::Motion(b, y)) => {
                a == b && (x == y || x == Travel::Full || y == Travel::Full)
            }
            (Self::Motion(Axis::Cc(a), _), Self::Control(b))
            | (Self::Control(b), Self::Motion(Axis::Cc(a), _)) => a == b,
            _ => self == other,
        }
    }

    pub fn glyph_code(self) -> u16 {
        match self {
            Self::Note(n) => u16::from(n) + 1,
            Self::Control(n) => u16::from(n) + 129,
            Self::Motion(axis, travel) => {
                let source = match axis {
                    Axis::Pitch => 0,
                    Axis::Cc(number) => 1 + u16::from(number),
                };
                let direction = match travel {
                    Travel::Full => 0,
                    Travel::Rising => 1,
                    Travel::Falling => 2,
                };
                256 + source * 3 + direction
            }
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

pub(crate) const MENU: [Button; 8] = [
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
            Self::Strings => {
                let mut labels_for_strings = InstrumentKeys::Strings.captions(labels);
                labels_for_strings.push(&labels.pc_midi_whammy);
                labels_for_strings
            }
            Self::Drums => DrumSurface::ALL
                .map(|surface| surface.caption(labels))
                .into(),
        }
    }

    pub fn has_action(self, row: usize) -> bool {
        self == Self::Strings && row == WHAMMY || self.button(row).is_some()
    }

    pub fn button(self, row: usize) -> Option<Button> {
        match self {
            Self::General => MENU.get(row).copied(),
            Self::Strings => InstrumentKeys::Strings.button(row),
            Self::Drums => Some(DrumSurface::ALL.get(row)?.button()),
        }
    }
}

type Pair = [Option<Trigger>; 2];

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Bindings {
    general: [Pair; MENU.len()],
    strings: [Pair; STRINGS],
    #[serde(deserialize_with = "legacy::drum_rows")]
    drums: [Pair; DrumSurface::ALL.len()],
}

impl Bindings {
    pub const COUNT: usize = MENU.len() + STRINGS + DrumSurface::ALL.len();

    /// Only enforce a lane when both surfaces can be played independently.
    pub fn paired_drums(&self) -> [bool; 3] {
        let mapped = |row: usize| {
            let mut keys = self.drums[row].iter().flatten().peekable();
            keys.peek().is_some() && keys.all(|key| matches!(key, Trigger::Note(_)))
        };
        std::array::from_fn(|lane| mapped(lane + 1) && mapped(lane + 5))
    }

    pub fn surface(&self, key: Trigger) -> Option<DrumSurface> {
        let index = self
            .drums
            .iter()
            .position(|pair| pair.contains(&Some(key)))?;
        DrumSurface::ALL.get(index).copied()
    }

    pub fn rows(&self, bank: Bank) -> &[Pair] {
        match bank {
            Bank::General => &self.general,
            Bank::Strings => &self.strings,
            Bank::Drums => &self.drums,
        }
    }

    pub fn valid(&self) -> bool {
        Bank::ALL.into_iter().all(|bank| {
            let mut seen = Vec::new();
            self.rows(bank).iter().enumerate().all(|(row, pair)| {
                pair.iter().flatten().all(|&key| {
                    let valid = match key {
                        Trigger::Note(n) => n <= 127,
                        Trigger::Control(n) => n <= 119,
                        Trigger::Motion(axis, travel) => {
                            axis.valid()
                                && (travel == Travel::Full)
                                    == (bank == Bank::Strings && row == WHAMMY)
                        }
                    };
                    if !valid || seen.iter().any(|&old| key.conflicts(old)) {
                        return false;
                    }
                    seen.push(key);
                    true
                })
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
            // A full-range axis and its two directions cannot drive different
            // actions at once. Swap exact duplicates only between like actions.
            for (index, pair) in rows.iter_mut().enumerate() {
                for old in pair
                    .iter_mut()
                    .filter(|old| old.is_some_and(|other| key.conflicts(other)))
                {
                    let compatible = bank != Bank::Strings || (index == WHAMMY) == (row == WHAMMY);
                    *old = if compatible && *old == Some(key) {
                        previous
                    } else {
                        None
                    };
                }
            }
            rows[row][column] = Some(key);
        }
        true
    }

    pub fn uses_motion(&self, bank: Bank, axis: Axis) -> bool {
        self.rows(bank)
            .iter()
            .flatten()
            .flatten()
            .any(|&key| matches!(key, Trigger::Motion(a, _) if a == axis))
    }

    pub fn uses_axis(&self, bank: Bank, axis: Axis) -> bool {
        self.rows(bank)
            .iter()
            .flatten()
            .flatten()
            .any(|&key| key.conflicts(Trigger::Motion(axis, Travel::Full)))
    }

    pub fn whammy(&self, key: Trigger) -> bool {
        self.strings[WHAMMY].contains(&Some(key))
    }

    pub fn button(&self, bank: Bank, key: Trigger) -> Option<Button> {
        let row = self
            .rows(bank)
            .iter()
            .position(|pair| pair.contains(&Some(key)))?;
        bank.button(row)
    }
}
