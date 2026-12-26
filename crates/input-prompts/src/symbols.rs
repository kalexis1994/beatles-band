//! Order of the 17 non-empty cells in the BLES00532 controller font.
use crate::{
    controls::Device,
    glyphs::{self, Glyph, INK, IVORY},
    lettering::word,
};

pub const CELL_COUNT: usize = 17;

pub fn bindings(device: Device, playstation: bool) -> [&'static str; CELL_COUNT] {
    let [accept, back, square, triangle, bumper, start, select] = match device {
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
        Device::Xbox if playstation => [
            "pad-CROSS",
            "pad-CIRCLE",
            "pad-SQUARE",
            "pad-TRIANGLE",
            "pad-R1",
            "pad-START",
            "pad-SELECT",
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
    };
    // The game selects the fret cells for a guitar even in ordinary
    // menus. Keep showing the current desktop navigation bindings there.
    let frets = match device {
        Device::Keyboard | Device::Mouse => [accept, back, square, triangle],
        Device::Xbox => ["fret-green", "fret-red", "fret-blue", "fret-yellow"],
    };
    [
        accept,
        back,
        square,
        triangle,
        frets[0],
        frets[1],
        frets[2],
        frets[3],
        "drum-green",
        "drum-red",
        "drum-blue",
        "drum-yellow",
        bumper,
        start,
        "instrument-pedal",
        select,
        "instrument-mic",
    ]
}

fn square(paths: String) -> Glyph {
    Glyph { width: 64, paths }
}

fn playstation(name: &str) -> Glyph {
    let (color, shape) = match name {
        "CROSS" => ("#8bbafa", "M20 20L44 44M20 44L44 20"),
        "CIRCLE" => ("#ff5361", "M32 16A16 16 0 1 1 32 48A16 16 0 1 1 32 16Z"),
        "SQUARE" => ("#ff99bf", "M18 18H46V46H18Z"),
        "TRIANGLE" => ("#7dd89f", "M32 15L49 43H15Z"),
        _ => {
            let size = if name == "R1" { 22. } else { 11. };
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
    fn desktop_profiles_show_escape_for_back() {
        for device in [Device::Keyboard, Device::Mouse] {
            assert_eq!(bindings(device, false)[1], "key-ESC");
        }
    }

    #[test]
    fn guitar_menu_slots_follow_the_active_desktop_device() {
        for device in [Device::Keyboard, Device::Mouse] {
            let cells = bindings(device, false);
            assert_eq!(cells[4..8], cells[0..4]);
        }
        assert_eq!(bindings(Device::Xbox, false)[4], "fret-green");
    }

    #[test]
    fn every_prompt_has_an_exported_vector_source() {
        let items = glyphs::collection();
        for device in [Device::Keyboard, Device::Mouse, Device::Xbox] {
            for ps in [false, true] {
                for name in bindings(device, ps) {
                    assert!(items.iter().any(|(key, _)| key == name), "{name}");
                }
            }
        }
    }
}
