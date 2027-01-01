//! Order of the 17 non-empty cells in the BLES00532 controller font.
use crate::{
    controls::Device,
    glyphs::{self, Glyph, INK, IVORY},
    lettering::word,
};

pub const CELL_COUNT: usize = 17;

pub fn bindings(device: Device) -> [&'static str; CELL_COUNT] {
    cells(match device {
        Device::Keyboard => [
            "key-RETURN",
            "key-ESC",
            "key-A",
            "key-S",
            "key-W",
            "key-SPACEBAR",
            "key-TAB",
        ],
        Device::Mouse => [
            "mouse-LEFT",
            "key-ESC",
            "key-A",
            "key-S",
            "key-W",
            "mouse-MIDDLE",
            "key-TAB",
        ],
        Device::DualSense => [
            "pad-CROSS",
            "pad-CIRCLE",
            "pad-SQUARE",
            "pad-TRIANGLE",
            "pad-R1",
            "pad-OPTIONS",
            "pad-CREATE",
        ],
        Device::Xbox => [
            "xbox-A",
            "xbox-B",
            "xbox-X",
            "xbox-Y",
            "xbox-RB",
            "xbox-MENU",
            "xbox-VIEW",
        ],
    })
}

/// Menu keys used by the native SDL2 cellPad keyboard fallback.
pub fn sdl_keyboard_bindings() -> [&'static str; CELL_COUNT] {
    cells([
        "key-Z",
        "key-X",
        "key-A",
        "key-S",
        "key-W",
        "key-RETURN",
        "key-TAB",
    ])
}

fn cells(
    [accept, back, square, triangle, bumper, start, select]: [&'static str; 7],
) -> [&'static str; CELL_COUNT] {
    // During transitions the footer can request any of the three virtual
    // button families before the guest has released the previous role.
    let actions = [accept, back, square, triangle];
    let mut prompts = [accept; CELL_COUNT];
    for family in prompts[..12].chunks_exact_mut(actions.len()) {
        family.copy_from_slice(&actions);
    }
    prompts[12..].copy_from_slice(&[bumper, start, "instrument-pedal", select, "instrument-mic"]);
    prompts
}

fn square(paths: String) -> Glyph {
    Glyph { width: 64, paths }
}

pub fn playstation(name: &str) -> Glyph {
    let (color, shape) = match name {
        "OPTIONS" => ("#fff1cb", "M18 22H46M18 32H46M18 42H46"),
        "CREATE" => ("#fff1cb", "M22 38L14 27M32 34V18M42 38L50 27"),
        "CROSS" => ("#8bbafa", "M20 20L44 44M20 44L44 20"),
        "CIRCLE" => ("#ff5361", "M32 16A16 16 0 1 1 32 48A16 16 0 1 1 32 16Z"),
        "SQUARE" => ("#ff99bf", "M18 18H46V46H18Z"),
        "TRIANGLE" => ("#7dd89f", "M32 15L49 43H15Z"),
        _ => {
            let size = if name.len() == 2 { 22. } else { 11. };
            return square(format!(
                r#"<rect x="2" y="12" width="60" height="40" rx="5" fill="{INK}" stroke="{IVORY}" stroke-width="3"/>{}"#,
                word(name, 32., 32., size, IVORY)
            ));
        }
    };
    square(format!(
        r#"<circle cx="32" cy="32" r="30" fill="{INK}" stroke="{IVORY}" stroke-width="3"/><path d="{shape}" fill="none" stroke="{color}" stroke-width="5" stroke-linecap="round"/>"#
    ))
}

pub fn artwork(name: &str) -> Option<Glyph> {
    let (kind, label) = name.split_once('-')?;
    let color = match label {
        "green" => "#72bb24",
        "blue" => "#198de4",
        "red" => "#e53128",
        "yellow" => "#ffe12f",
        "orange" => "#ff8a26",
        _ => IVORY,
    };
    Some(match kind {
        "key" => glyphs::key(label),
        "xbox" => glyphs::xbox(label),
        "mouse" => glyphs::mouse(label),
        "pad" => playstation(label),
        "fret" => square(format!(
            r#"<rect x="2" y="23" width="60" height="18" rx="3" fill="{color}" stroke="{INK}" stroke-width="3"/>"#
        )),
        "drum" => square(format!(
            r##"<circle cx="32" cy="32" r="30" fill="{color}" stroke="{INK}" stroke-width="4"/><circle cx="32" cy="32" r="18" fill="#565762"/>"##
        )),
        "cymbal" => square(format!(
            r#"<path d="M32 28V55M21 59L32 51L43 59" stroke="{INK}" stroke-width="8" stroke-linecap="round" fill="none"/><path d="M32 28V55M21 59L32 51L43 59" stroke="{IVORY}" stroke-width="3" fill="none"/>
            <g transform="rotate(-13 32 26)"><ellipse cx="32" cy="27" rx="30" ry="12" fill="{color}" stroke="{INK}" stroke-width="4"/>
            <path d="M10 26Q31 40 54 26M23 24Q32 7 41 24Z" fill="{color}" stroke="{INK}" stroke-width="3"/><circle cx="32" cy="15" r="4" fill="{INK}"/></g>"#
        )),
        "instrument" if label == "mic" => square(format!(
            r#"<path d="M11 22L22 11L59 50L50 59Z" fill="{IVORY}" stroke="{INK}" stroke-width="4"/><circle cx="16" cy="16" r="13" fill="{IVORY}" stroke="{INK}" stroke-width="4"/><path d="M7 25L25 7" stroke="{INK}" stroke-width="3"/>"#
        )),
        "instrument" if label == "pedal" => square(format!(
            r#"<path d="M12 54L29 9Q36 0 49 9T51 28L29 61Z" fill="{IVORY}" stroke="{INK}" stroke-width="4"/><path d="M16 46L33 52M30 19L47 25M27 26L44 32" stroke="{INK}" stroke-width="4"/>"#
        )),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sdl_keyboard_uses_the_same_menu_keys_on_virtual_instruments() {
        let cells = sdl_keyboard_bindings();
        assert_eq!(&cells[..2], &["key-Z", "key-X"]);
        assert_eq!(&cells[4..8], &cells[..4]);
        assert_eq!(&cells[8..12], &cells[..4]);
        assert_eq!(cells[13], "key-RETURN");
    }

    #[test]
    fn desktop_profiles_show_escape_for_back() {
        for device in [Device::Keyboard, Device::Mouse] {
            assert_eq!(bindings(device)[1], "key-ESC");
        }
    }

    #[test]
    fn virtual_instrument_menu_slots_follow_the_physical_device() {
        for device in [
            Device::Keyboard,
            Device::Mouse,
            Device::Xbox,
            Device::DualSense,
        ] {
            let cells = bindings(device);
            assert_eq!(cells[4..8], cells[0..4]);
            assert_eq!(cells[8..12], cells[0..4]);
        }
        assert_eq!(&bindings(Device::Xbox)[4..6], &["xbox-A", "xbox-B"]);
        assert_eq!(
            &bindings(Device::DualSense)[4..6],
            &["pad-CROSS", "pad-CIRCLE"]
        );
    }

    #[test]
    fn every_prompt_has_an_exported_vector_source() {
        let items = glyphs::collection();
        for device in [
            Device::Keyboard,
            Device::Mouse,
            Device::Xbox,
            Device::DualSense,
        ] {
            for name in bindings(device) {
                assert!(items.iter().any(|(key, _)| key == name), "{name}");
            }
        }
    }
}
