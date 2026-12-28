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

/// Numeric values form the D3D12 adapter contract. Native is the migration
/// default for existing DLAA and FSR Native AA configurations.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
#[repr(u32)]
pub(crate) enum ScalingProfile {
    #[default]
    Native,
    Quality,
    Balanced,
    Performance,
}

impl ScalingProfile {
    pub fn cycle(self, forward: bool) -> Self {
        use ScalingProfile::*;
        match (self, forward) {
            (Native, true) | (Balanced, false) => Quality,
            (Quality, true) | (Performance, false) => Balanced,
            (Balanced, true) | (Native, false) => Performance,
            (Performance, true) | (Quality, false) => Native,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Reconstruction::*, ScalingProfile::*};
    use crate::display::{Control, Display, Settings};

    #[test]
    fn existing_native_modes_keep_their_resolution_and_edits_require_apply() {
        let mut draft: Settings = serde_json::from_str(
            r#"{"reconstruction":"dlss","resolution":"1920x1080","fullscreen":true,"hdr":false,"vsync":true}"#
        ).unwrap();
        let mut display = Display {
            current: draft,
            reconstruction_support: 3,
            ..Default::default()
        };
        assert_eq!(draft.scaling_profile, Native);
        for expected in [Quality, Balanced, Performance, Native] {
            display.change(&mut draft, Control::ScalingProfile, true);
            assert_eq!(draft.scaling_profile, expected);
            assert_eq!(draft.resolution.size(), [1920, 1080]);
        }
        display.change(&mut draft, Control::ScalingProfile, false);
        display.change(&mut draft, Control::Reconstruction, true);
        assert_eq!(draft.reconstruction, Fsr);
        assert_eq!(draft.scaling_profile, Performance);
        assert_eq!(display.current.scaling_profile, Native);
        assert!(display.pending.is_none());
        display.change(&mut draft, Control::Apply, true);
        assert_eq!(display.pending, Some(draft));
        assert_eq!(
            serde_json::from_value::<Settings>(serde_json::to_value(draft).unwrap()).unwrap(),
            draft
        );
    }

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
