//! Raw MIDI axis values stay intact until the destination action is known.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Axis {
    Pitch,
    Cc(u8),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Travel {
    Rising,
    Falling,
    Full,
}

impl Axis {
    pub fn valid(self) -> bool {
        matches!(self, Self::Pitch | Self::Cc(0..=119))
    }
    pub fn whammy(self, value: u16) -> u8 {
        match self {
            Self::Pitch => ((i32::from(value.min(16383)).abs_diff(8192) * 255 + 4096) / 8192) as u8,
            Self::Cc(_) => ((value.min(127) * 255 + 63) / 127) as u8,
        }
    }
}

/// Remember the last extreme so small incremental turns accumulate. A long
/// sweep produces one stroke and only a deliberate reversal can produce another.
#[derive(Default, Copy, Clone)]
pub struct Motion {
    extreme: Option<u16>,
    pub active: Option<Travel>,
}

impl Motion {
    pub fn at(previous: Option<u16>) -> Self {
        Self {
            extreme: previous,
            active: None,
        }
    }

    pub fn update(&mut self, axis: Axis, value: u16) {
        use Travel::{Falling, Rising};
        if axis == Axis::Pitch {
            // A spring return must release the current stroke without triggering
            // the opposite one. Use a smaller threshold on the way back.
            self.active = match value {
                12288.. => Some(Rising),
                ..=4096 => Some(Falling),
                6144..=10240 => None,
                _ => self.active,
            };
            return;
        }
        let value = value.min(127);
        let previous = self
            .extreme
            .get_or_insert(if value == 127 { 0 } else { value });
        const HYSTERESIS: u16 = 4;
        if value >= *previous + HYSTERESIS {
            self.active = Some(Rising);
        } else if *previous >= value + HYSTERESIS {
            self.active = Some(Falling);
        }
        match self.active {
            Some(Rising) => *previous = (*previous).max(value),
            Some(Falling) => *previous = (*previous).min(value),
            _ => {}
        }
    }
}
