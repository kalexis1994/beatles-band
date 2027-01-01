//! Device silhouettes share a 96 by 64 design grid. The user's controller
//! profile is independent of both the instrument and the last button pressed.
use crate::guitar::Style;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceIcon {
    Keyboard,
    Xbox,
    DualSense,
    Midi,
    Drums,
    Guitar(Style),
}

impl DeviceIcon {
    pub const ALL: [Self; 11] = [
        Self::Keyboard,
        Self::Xbox,
        Self::DualSense,
        Self::Midi,
        Self::Drums,
        Self::Guitar(Style::RockBand),
        Self::Guitar(Style::GuitarHero),
        Self::Guitar(Style::Live),
        Self::Guitar(Style::Mustang),
        Self::Guitar(Style::Squier),
        Self::Guitar(Style::Generic),
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Keyboard => "keyboard",
            Self::Xbox => "xbox",
            Self::DualSense => "dualsense",
            Self::Midi => "midi",
            Self::Drums => "drums",
            Self::Guitar(Style::RockBand) => "guitar-rock-band",
            Self::Guitar(Style::GuitarHero) => "guitar-hero",
            Self::Guitar(Style::Live) => "guitar-live",
            Self::Guitar(Style::Mustang) => "guitar-mustang",
            Self::Guitar(Style::Squier) => "guitar-squier",
            Self::Guitar(Style::Generic) => "guitar-generic",
        }
    }

    pub fn svg(self) -> &'static str {
        match self {
            Self::Keyboard => include_str!("device_icons/keyboard.svg"),
            Self::Xbox => include_str!("device_icons/xbox.svg"),
            Self::DualSense => include_str!("device_icons/dualsense.svg"),
            Self::Drums => include_str!("device_icons/drums.svg"),
            Self::Midi => include_str!("device_icons/midi.svg"),
            Self::Guitar(Style::RockBand) => include_str!("device_icons/guitar-rock-band.svg"),
            Self::Guitar(Style::GuitarHero) => include_str!("device_icons/guitar-hero.svg"),
            Self::Guitar(Style::Live) => include_str!("device_icons/guitar-live.svg"),
            Self::Guitar(Style::Mustang) => include_str!("device_icons/guitar-mustang.svg"),
            Self::Guitar(Style::Generic) => include_str!("device_icons/guitar-generic.svg"),
            Self::Guitar(Style::Squier) => include_str!("device_icons/guitar-squier.svg"),
        }
    }
}
