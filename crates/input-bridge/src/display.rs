//! Host output settings never change the guest video mode or UI coordinates.
use serde::{Deserialize, Serialize};

#[cfg(windows)]
mod output;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub(crate) enum Resolution {
    #[serde(rename = "1280x720")]
    Hd,
    #[serde(rename = "1600x900")]
    HdPlus,
    #[default]
    #[serde(rename = "1920x1080")]
    FullHd,
    #[serde(rename = "2560x1440")]
    Qhd,
    #[serde(rename = "3840x2160")]
    Uhd,
}

impl Resolution {
    pub fn size(self) -> [u32; 2] {
        match self {
            Self::Hd => [1280, 720],
            Self::HdPlus => [1600, 900],
            Self::FullHd => [1920, 1080],
            Self::Qhd => [2560, 1440],
            Self::Uhd => [3840, 2160],
        }
    }

    fn cycle(self, forward: bool) -> Self {
        let modes = [Self::Hd, Self::HdPlus, Self::FullHd, Self::Qhd, Self::Uhd];
        let current = modes.iter().position(|r| *r == self).unwrap_or_default();
        modes[(current + if forward { 1 } else { modes.len() - 1 }) % modes.len()]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub(crate) struct Settings {
    pub resolution: Resolution,
    pub fullscreen: bool,
    pub hdr: bool,
    pub vsync: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            resolution: Resolution::FullHd,
            fullscreen: false,
            hdr: false,
            vsync: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Control {
    Mode,
    Resolution,
    Hdr,
    Vsync,
    Apply,
}

#[derive(Default)]
pub(crate) struct Display {
    pub current: Settings,
    pub available: bool,
    pub hdr_available: bool,
    pub pending: Option<Settings>,
    pub failed: bool,
    pub saved: bool,
}

impl Display {
    pub fn change(&mut self, draft: &mut Settings, control: Control, forward: bool) {
        if self.pending.is_some() {
            return;
        }
        self.failed = false;
        self.saved = false;
        match control {
            Control::Mode => draft.fullscreen = !draft.fullscreen,
            Control::Resolution => draft.resolution = draft.resolution.cycle(forward),
            Control::Hdr if self.hdr_available => draft.hdr = !draft.hdr,
            Control::Hdr => {}
            Control::Vsync => draft.vsync = !draft.vsync,
            Control::Apply => {
                draft.hdr &= self.hdr_available;
                self.pending = Some(*draft);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drafts_do_not_change_output_and_unsupported_hdr_cannot_be_requested() {
        let mut display = Display::default();
        let mut draft = display.current;
        display.change(&mut draft, Control::Resolution, true);
        display.change(&mut draft, Control::Mode, true);
        display.change(&mut draft, Control::Hdr, true);
        assert_eq!(display.current, Settings::default());
        assert_eq!(draft.resolution.size(), [2560, 1440]);
        assert!(!draft.hdr);
        assert!(draft.fullscreen);
        assert!(display.pending.is_none());
        display.change(&mut draft, Control::Apply, true);
        assert_eq!(display.pending, Some(draft));
        let bytes = serde_json::to_vec(&draft).unwrap();
        assert_eq!(serde_json::from_slice::<Settings>(&bytes).unwrap(), draft);
        assert!(serde_json::from_str::<Resolution>(r#""99999x0""#).is_err());
    }

    #[test]
    fn resolution_cycles_in_both_directions() {
        assert_eq!(Resolution::Hd.cycle(false), Resolution::Uhd);
        assert_eq!(Resolution::Uhd.cycle(true), Resolution::Hd);
    }
}
