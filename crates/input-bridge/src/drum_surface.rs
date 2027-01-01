//! Physical surfaces stay distinct until the final five-button report.
//! The first five positions are the original on-disk MIDI binding order.
use crate::ui_locale::Labels;
use input_prompts::controls::Button;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DrumSurface {
    RedPad,
    YellowTom,
    BlueTom,
    GreenTom,
    Kick,
    YellowCymbal,
    BlueCymbal,
    GreenCymbal,
}

impl DrumSurface {
    pub const ALL: [Self; 8] = [
        Self::RedPad,
        Self::YellowTom,
        Self::BlueTom,
        Self::GreenTom,
        Self::Kick,
        Self::YellowCymbal,
        Self::BlueCymbal,
        Self::GreenCymbal,
    ];

    pub fn button(self) -> Button {
        match self {
            Self::RedPad => Button::Circle,
            Self::YellowTom | Self::YellowCymbal => Button::Triangle,
            Self::BlueTom | Self::BlueCymbal => Button::Square,
            Self::GreenTom | Self::GreenCymbal => Button::Cross,
            Self::Kick => Button::LeftBumper,
        }
    }

    pub fn caption(self, labels: &Labels) -> &str {
        match self {
            Self::RedPad => &labels.pc_red_pad,
            Self::YellowTom => &labels.pc_yellow_tom,
            Self::BlueTom => &labels.pc_blue_tom,
            Self::GreenTom => &labels.pc_green_tom,
            Self::Kick => &labels.pc_kick,
            Self::YellowCymbal => &labels.pc_yellow_cymbal,
            Self::BlueCymbal => &labels.pc_blue_cymbal,
            Self::GreenCymbal => &labels.pc_green_cymbal,
        }
    }
}
