//! Player-specific chart translation. Device drivers normalize buttons into
//! row-major order. The chart and scoring engine keep the authored slot IDs.
//! No receiver, game memory, key codes, colors or drawing APIs belong here.
#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Guitar,
    GuitarLive,
    GuitarPro,
}

/// The source format is a separate decision from the player's instrument.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    FiveFret,
    SixFret,
    Strings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Adaptation {
    Native,
    FiveToSix,
    LegacyFrets,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Position {
    pub lane: usize,
    pub row: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LayoutError {
    InvalidDimensions,
    UnreachableSlot,
    DuplicateButton,
}

/// One unique physical button per chart slot. Spare positions stay inactive.
/// Layouts of different instruments may use different numbers of chart slots.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Layout<const SLOTS: usize> {
    lanes: usize,
    rows: usize,
    buttons: [usize; SLOTS],
}

impl<const SLOTS: usize> Layout<SLOTS> {
    pub const fn new(
        lanes: usize,
        rows: usize,
        buttons: [usize; SLOTS],
    ) -> Result<Self, LayoutError> {
        let Some(count) = lanes.checked_mul(rows) else {
            return Err(LayoutError::InvalidDimensions);
        };
        if count == 0 || SLOTS == 0 {
            return Err(LayoutError::InvalidDimensions);
        }
        let mut i = 0;
        while i < SLOTS {
            if buttons[i] >= count {
                return Err(LayoutError::UnreachableSlot);
            }
            let mut j = 0;
            while j < i {
                if buttons[j] == buttons[i] {
                    return Err(LayoutError::DuplicateButton);
                }
                j += 1;
            }
            i += 1;
        }
        Ok(Self {
            lanes,
            rows,
            buttons,
        })
    }

    pub const fn lanes(self) -> usize {
        self.lanes
    }
    pub const fn rows(self) -> usize {
        self.rows
    }
    pub const fn buttons(self) -> [usize; SLOTS] {
        self.buttons
    }

    pub fn positions(self) -> [Position; SLOTS] {
        self.buttons.map(|button| Position {
            lane: button % self.lanes,
            row: button / self.lanes,
        })
    }

    pub fn slot(self, position: Position) -> Option<usize> {
        if position.lane >= self.lanes || position.row >= self.rows {
            return None;
        }
        self.buttons
            .iter()
            .position(|&button| button == position.row * self.lanes + position.lane)
    }

    pub fn held(self, buttons: &[bool]) -> Option<[bool; SLOTS]> {
        (buttons.len() == self.lanes * self.rows)
            .then(|| self.buttons.map(|button| buttons[button]))
    }
}

impl Mode {
    /// Reject missing information instead of inventing a Pro fingering or
    /// silently dropping notes from a six-button part.
    pub const fn adaptation(self, source: Format) -> Option<Adaptation> {
        match (self, source) {
            (Self::Guitar, Format::FiveFret)
            | (Self::GuitarLive, Format::SixFret)
            | (Self::GuitarPro, Format::Strings) => Some(Adaptation::Native),
            (Self::GuitarLive, Format::FiveFret) => Some(Adaptation::FiveToSix),
            (Self::GuitarPro, Format::FiveFret) => Some(Adaptation::LegacyFrets),
            _ => None,
        }
    }

    /// The five-slot game contract. Upper buttons precede lower buttons.
    /// The Live upper-right button has no equivalent in a five-fret part.
    pub const fn five_fret(self) -> Layout<5> {
        match self.adaptation(Format::FiveFret) {
            Some(Adaptation::FiveToSix) => LIVE,
            _ => STANDARD,
        }
    }
}

const STANDARD: Layout<5> = match Layout::new(5, 1, [0, 1, 2, 3, 4]) {
    Ok(layout) => layout,
    Err(_) => panic!("Invalid standard fret layout"),
};
const LIVE: Layout<5> = match Layout::new(3, 2, [3, 4, 5, 0, 1]) {
    Ok(layout) => layout,
    Err(_) => panic!("Invalid Live fret layout"),
};
