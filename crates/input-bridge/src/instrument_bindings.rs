//! Gameplay actions are shared by desktop and controller layouts. The order
//! of each group is also the on-disk binding order.
use crate::ui_locale::Labels;
use input_prompts::controls::Button;
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum InstrumentKeys {
    Strings = 0,
    Drums = 1,
}

impl InstrumentKeys {
    pub fn button(self, row: usize) -> Option<Button> {
        use crate::instrument::GuitarAction::*;
        use Button::*;
        Some(match self {
            InstrumentKeys::Strings => [
                Green,
                Red,
                Yellow,
                Blue,
                Orange,
                StrumUp,
                StrumDown,
                Beatlemania,
            ]
            .get(row)?
            .button(),
            InstrumentKeys::Drums => [Circle, Triangle, Square, Cross, LeftBumper]
                .get(row)
                .copied()?,
        })
    }

    pub fn defaults(self) -> &'static [[u16; 2]] {
        match self {
            Self::Strings => &[
                [112, 86],
                [113, 67],
                [114, 88],
                [115, 90],
                [116, 160],
                [38, 2],
                [40, 1],
                [9, 4],
            ],
            Self::Drums => &[[112, 65], [113, 83], [114, 68], [115, 70], [116, 32]],
        }
    }

    pub fn captions(self, labels: &Labels) -> Vec<&str> {
        match self {
            Self::Strings => vec![
                &labels.pc_green,
                &labels.pc_red,
                &labels.pc_yellow,
                &labels.pc_blue,
                &labels.pc_orange,
                &labels.pc_strum_up,
                &labels.pc_strum_down,
                &labels.pc_beatlemania,
            ],
            Self::Drums => vec![
                &labels.pc_red,
                &labels.pc_yellow,
                &labels.pc_blue,
                &labels.pc_green,
                &labels.pc_kick,
            ],
        }
    }
}
