//! The six small action cells in the native help bar share the 64-unit grid.
//! Codes are stable so cached legends can outlive a receiver disconnect.
use crate::{glyphs::Glyph, lettering::word};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    RockBand,
    GuitarHero,
    Live,
    Mustang,
    Squier,
}

const BASE: u16 = 800;
const COMMANDS: u16 = 6;
/// Black row followed by white row. The two yellow buttons share one action.
pub const LIVE_COLOR_SLOTS: [usize; 6] = [0, 1, 2, 2, 3, 4];
const INK: &str = "#10152a";
const CREAM: &str = "#fff2d2";
const COLORS: [&str; 5] = ["#84df50", "#ff5351", "#ffdf38", "#55bbff", "#ff962e"];

impl Style {
    pub const ALL: [Self; 5] = [
        Self::RockBand,
        Self::GuitarHero,
        Self::Live,
        Self::Mustang,
        Self::Squier,
    ];

    /// The first five slots use green, red, yellow, blue, orange. The last is Select.
    pub fn code(self, slot: u16) -> Option<u16> {
        (slot < COMMANDS).then(|| BASE + self as u16 * COMMANDS + slot)
    }
}

pub(crate) fn catalog() -> impl Iterator<Item = (String, Glyph)> {
    (BASE..BASE + COMMANDS * Style::ALL.len() as u16)
        .filter_map(|code| Some((format!("mapped-{code}"), glyph(code)?)))
}

pub fn glyph(code: u16) -> Option<Glyph> {
    let index = code.checked_sub(BASE)?;
    let style = *Style::ALL.get(usize::from(index / COMMANDS))?;
    let slot = usize::from(index % COMMANDS);
    let paths = if let Some(&color) = COLORS.get(slot) {
        match style {
            Style::RockBand => format!(
                r#"<rect x="2" y="13" width="60" height="38" rx="8" fill="{INK}" stroke="{CREAM}" stroke-width="3"/><rect x="7" y="18" width="50" height="25" rx="4" fill="{color}"/><path d="M13 24H51" stroke="{CREAM}" stroke-width="3" stroke-linecap="round"/>"#
            ),
            Style::GuitarHero => format!(
                r#"<path d="M10 12H54L62 41L53 52H11L2 41Z" fill="{INK}" stroke="{CREAM}" stroke-width="3" stroke-linejoin="round"/><path d="M14 17H50L56 39H8Z" fill="{color}"/><path d="M20 23H44" stroke="{CREAM}" stroke-width="3" stroke-linecap="round"/>"#
            ),
            Style::Live => live(slot, color),
            Style::Mustang | Style::Squier => pro(style, slot, color),
        }
    } else {
        format!(
            r#"<rect x="2" y="15" width="60" height="34" rx="16" fill="{INK}" stroke="{CREAM}" stroke-width="3"/><path d="M20 32H44" stroke="{CREAM}" stroke-width="6" stroke-linecap="round"/>"#
        )
    };
    Some(Glyph { width: 64, paths })
}

/// Both physical yellow positions light up for the same gameplay command.
fn live(slot: usize, color: &str) -> String {
    let mut art = format!(
        r#"<rect x="1" y="7" width="62" height="50" rx="9" fill="{INK}" stroke="{CREAM}" stroke-width="2"/>"#
    );
    for (position, action) in LIVE_COLOR_SLOTS.into_iter().enumerate() {
        let x = 5 + 19 * (position % 3);
        let y = if position < 3 { 12 } else { 34 };
        let fill = if action == slot {
            color
        } else if position < 3 {
            INK
        } else {
            CREAM
        };
        let edge = if action == slot { color } else { CREAM };
        art += &format!(
            r#"<rect x="{x}" y="{y}" width="16" height="18" rx="3" fill="{fill}" stroke="{edge}" stroke-width="1.5"/>"#
        );
    }
    art
}

fn pro(style: Style, slot: usize, color: &str) -> String {
    let shape = if style == Style::Mustang {
        "M10 5H54Q59 5 59 10V54Q59 59 54 59H10Q5 59 5 54V10Q5 5 10 5Z"
    } else {
        "M32 4Q65 4 56 25Q48 46 36 58Q32 62 28 58Q16 46 8 25Q-1 4 32 4Z"
    };
    let center = if style == Style::Mustang { 32. } else { 27. };
    let number = word(&(slot + 1).to_string(), 32., center, 24., INK);
    format!(r#"<path d="{shape}" fill="{color}" stroke="{INK}" stroke-width="4"/>{number}"#)
}
