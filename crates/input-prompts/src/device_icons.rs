//! Device silhouettes share a 96 by 64 design grid. The user's controller
//! profile is independent of both the instrument and the last button pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceIcon {
    Keyboard,
    Xbox,
    DualSense,
    Midi,
}

impl DeviceIcon {
    pub const ALL: [Self; 4] = [Self::Keyboard, Self::Xbox, Self::DualSense, Self::Midi];

    pub fn name(self) -> &'static str {
        match self {
            Self::Keyboard => "keyboard",
            Self::Xbox => "xbox",
            Self::DualSense => "dualsense",
            Self::Midi => "midi",
        }
    }

    pub fn svg(self) -> &'static str {
        match self {
            Self::Keyboard => include_str!("device_icons/keyboard.svg"),
            Self::Xbox => include_str!("device_icons/xbox.svg"),
            Self::DualSense => include_str!("device_icons/dualsense.svg"),
            Self::Midi => include_str!("device_icons/midi.svg"),
        }
    }
}
