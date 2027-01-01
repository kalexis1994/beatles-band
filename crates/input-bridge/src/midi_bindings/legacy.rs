//! Import the original eight guitar rows and the separate wheel selectors.
//! A saved nine-row grid is authoritative, including deliberately empty cells.
use super::{Axis, Bank, Bindings, Pair, STRINGS, STRUM_DOWN, STRUM_UP, Travel, Trigger, WHAMMY};
use crate::drum_surface::DrumSurface;
use serde::Deserialize;

type DrumRows = [Pair; DrumSurface::ALL.len()];

pub(super) fn drum_rows<'de, D: serde::Deserializer<'de>>(input: D) -> Result<DrumRows, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Layout {
        Extended(DrumRows),
        Classic([Pair; 5]),
    }
    Ok(match Layout::deserialize(input)? {
        Layout::Extended(rows) => rows,
        Layout::Classic(rows) => {
            let mut extended = [[None; 2]; DrumSurface::ALL.len()];
            extended[..rows.len()].copy_from_slice(&rows);
            extended
        }
    })
}

#[derive(Deserialize, Default)]
pub(crate) struct StoredBindings {
    bindings: Option<Grid>,
    wheels: Option<Wheels>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Grid {
    Current(Bindings),
    Original(Original),
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Original {
    general: [Pair; 8],
    strings: [Pair; 8],
    #[serde(deserialize_with = "drum_rows")]
    drums: DrumRows,
}

#[derive(Deserialize)]
struct Wheels {
    pitch: Action,
    modulation: Action,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Action {
    Off,
    Strum,
    Whammy,
}

impl Default for Bindings {
    fn default() -> Self {
        StoredBindings::default().into()
    }
}

impl From<StoredBindings> for Bindings {
    fn from(saved: StoredBindings) -> Self {
        let old = match saved.bindings {
            Some(Grid::Current(bindings)) => return bindings,
            Some(Grid::Original(grid)) => grid,
            None => Original::default(),
        };
        let mut bindings = Bindings {
            general: old.general,
            strings: [[None; 2]; STRINGS],
            drums: old.drums,
        };
        bindings.strings[..8].copy_from_slice(&old.strings);
        let cc1_used = Bank::ALL
            .into_iter()
            .any(|bank| bindings.button(bank, Trigger::Control(1)).is_some());
        let wheels = saved.wheels.unwrap_or(Wheels {
            pitch: Action::Strum,
            modulation: if cc1_used {
                Action::Off
            } else {
                Action::Whammy
            },
        });
        for (axis, action) in [
            (Axis::Pitch, wheels.pitch),
            (Axis::Cc(1), wheels.modulation),
        ] {
            // Explicit digital controls have priority over old wheel presets.
            if axis == Axis::Cc(1)
                && bindings
                    .button(Bank::Strings, Trigger::Control(1))
                    .is_some()
            {
                continue;
            }
            let mut add = |row: usize, travel| {
                if let Some(slot) = bindings.strings[row].iter_mut().find(|cell| cell.is_none()) {
                    *slot = Some(Trigger::Motion(axis, travel));
                }
            };
            match action {
                Action::Whammy => add(WHAMMY, Travel::Full),
                Action::Strum if axis == Axis::Pitch => {
                    add(STRUM_UP, Travel::Rising);
                    add(STRUM_DOWN, Travel::Falling);
                }
                Action::Strum => add(STRUM_DOWN, Travel::Rising),
                Action::Off => {}
            }
        }
        bindings
    }
}
