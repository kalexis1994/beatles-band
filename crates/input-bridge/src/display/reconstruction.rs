//! Keep reconstruction independent from material quality. Only providers
//! explicitly confirmed by the active renderer may be selected.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
#[repr(u32)]
pub(crate) enum Reconstruction {
    #[default]
    Off = 0,
    Dlss = 1,
    Fsr = 2,
}

impl Reconstruction {
    pub fn supported(self, support: u32) -> bool {
        self == Self::Off || support & self as u32 != 0
    }

    pub fn cycle(self, support: u32, forward: bool) -> Self {
        let mut next = self;
        loop {
            next = match (next, forward) {
                (Self::Off, true) | (Self::Fsr, false) => Self::Dlss,
                (Self::Dlss, true) | (Self::Off, false) => Self::Fsr,
                _ => Self::Off,
            };
            if next.supported(support) {
                return next;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Reconstruction::*;

    #[test]
    fn skips_missing_providers_in_both_directions() {
        for (mask, first, last) in [
            (0, Off, Off),
            (1, Dlss, Dlss),
            (2, Fsr, Fsr),
            (3, Dlss, Fsr),
        ] {
            assert_eq!(Off.cycle(mask, true), first);
            assert_eq!(Off.cycle(mask, false), last);
            assert_eq!(first.cycle(mask, false), Off);
            assert_eq!(last.cycle(mask, true), Off);
        }
        assert_eq!(Dlss.cycle(3, true), Fsr);
        assert_eq!(Fsr.cycle(3, false), Dlss);
    }
}
