//! The physical input source and the instrument assigned to a player are
//! independent. Changing the most recent input device must never unplug it.
use input_prompts::controls::Button;
use std::sync::LazyLock;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Instrument {
    #[default]
    Guitar,
    Gamepad,
    Drums,
}

pub static PLAYER_ONE: LazyLock<Instrument> =
    LazyLock::new(|| match std::env::var("BAND_INSTRUMENT").as_deref() {
        Ok("gamepad") => Instrument::Gamepad,
        _ => Instrument::default(),
    });

#[repr(C)]
#[derive(Debug, PartialEq, Eq)]
pub struct Peripheral {
    pub class: u32,
    pub profile: u32,
}

impl Instrument {
    pub fn peripheral(self) -> Peripheral {
        match self {
            Self::Drums => Peripheral {
                class: 2,
                profile: 0xbf,
            },
            // The BLES00532 class/profile table resolves this pair to
            // type 12 (ps3_rb2_guitar), using the hx_ps3 five-fret layout.
            Self::Guitar => Peripheral {
                class: 1,
                profile: 0x7fff,
            },
            Self::Gamepad => Peripheral {
                class: 0,
                profile: 0,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuitarAction {
    Green,
    Red,
    Yellow,
    Blue,
    Orange,
    StrumUp,
    StrumDown,
    Beatlemania,
    Pause,
}

impl GuitarAction {
    // The instrument configuration assigns yellow to Triangle and blue
    // to Square. Keep this translation separate from desktop bindings.
    pub fn button(self) -> Button {
        match self {
            Self::Green => Button::Cross,
            Self::Red => Button::Circle,
            Self::Yellow => Button::Triangle,
            Self::Blue => Button::Square,
            Self::Orange => Button::LeftBumper,
            Self::StrumUp => Button::Up,
            Self::StrumDown => Button::Down,
            Self::Beatlemania => Button::Select,
            Self::Pause => Button::Start,
        }
    }
}
