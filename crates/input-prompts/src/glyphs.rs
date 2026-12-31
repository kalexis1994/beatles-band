//! SVG components share a 64-unit cap height and an ink outline for light scenes.
use crate::lettering::word;

pub const INK: &str = "#182030";
pub const IVORY: &str = "#fff1cb";
pub struct Glyph {
    pub width: u32,
    pub paths: String,
}

impl Glyph {
    pub fn svg(&self) -> String {
        let width = self.width;
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="64" viewBox="0 0 {width} 64">{}</svg>"#,
            self.paths
        )
    }
}

/// Compact note and controller badges use the same baseline as the keyboard caps.
/// Notes and switches occupy 1..=248. Each axis starting at 256 reserves
/// three badges for the full range, rising travel and falling travel.
pub fn midi(code: u16) -> Glyph {
    let width = 134;
    let paths = match code {
        256..=618 => return midi_axis(code-256),
        1..=248 => {
            let (icon, number) = if code <= 128 {
                (format!(r#"<path fill="{INK}" d="M37 14v26a10 8 -20 1 1 -5 -7V14h5c0 6 12 6 10 17 -2 -5 -6 -5 -10 -7Z"/>"#), code - 1)
            } else {
                (word("CC",33.,32.,16.,INK),code - 129)
            };
            let label = word(&number.to_string(),84.,32.,21.,INK);
            format!(r##"<rect x="3" y="6" width="128" height="52" rx="25" fill="{IVORY}" stroke="#561913" stroke-width="5"/>{icon}{label}"##)
        }
        _ => r##"<rect x="5" y="8" width="124" height="48" rx="24" fill="#781907" fill-opacity=".46" stroke="#f59a51" stroke-width="3"/><path d="M55 32h24m-12 -12v24" stroke="#ffd99c" stroke-width="5" stroke-linecap="round"/>"##.to_owned(),
    };
    Glyph { width, paths }
}

fn midi_axis(code: u16) -> Glyph {
    let name = match code / 3 {
        0 => "PITCH".to_owned(),
        2 => "MOD".to_owned(),
        n => format!("CC{}", n - 1),
    };
    // Keep both five-letter captions and their direction inside the
    // selection chevrons. The label alone is centered for a full-range axis.
    let (center, arrow) = match code % 3 {
        1 => (61., r#"<path d="M111 35L124 19L137 35H129V45H119V35Z"/>"#),
        2 => (61., r#"<path d="M111 29L124 45L137 29H129V19H119V29Z"/>"#),
        _ => (75., ""),
    };
    let height = if name.len() == 5 && !arrow.is_empty() {
        17.
    } else {
        20.
    };
    let label = word(&name, center, 32., height, INK);
    Glyph {
        width: 150,
        paths: format!(
            r##"<rect x="3" y="6" width="144" height="52" rx="25" fill="{IVORY}" stroke="#561913" stroke-width="5"/>{label}<g fill="{INK}">{arrow}</g>"##
        ),
    }
}

pub fn key(label: &str) -> Glyph {
    let width = match label {
        "LEFT" | "RIGHT" | "UP" | "DOWN" | "RETURN" | "SPACEBAR" => 64,
        "SPACE" => 150,
        "ENTER" | "SHIFT" => 106,
        _ => (label.chars().count() as u32 * 16 + 28).max(64),
    };
    let center = width as f32 / 2.;
    let body = width - 6;
    let face = width - 12;
    let rail = width - 26;
    let symbol = match label {
        "LEFT" | "RIGHT" | "UP" | "DOWN" => {
            let angle = match label {
                "UP" => 0,
                "RIGHT" => 90,
                "DOWN" => 180,
                _ => 270,
            };
            format!(
                r#"<path transform="rotate({angle} 32 28)" d="M32 41V15M20 27 32 15 44 27" stroke="{INK}" stroke-width="6" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#
            )
        }
        "RETURN" | "SPACEBAR" => {
            let line = if label == "RETURN" {
                "M48 15V29H16M27 18L16 29L27 40"
            } else {
                "M13 23V34H51V23"
            };
            format!(
                r#"<path d="{line}" stroke="{INK}" stroke-width="5" stroke-linejoin="round" stroke-linecap="round" fill="none"/>"#
            )
        }
        "SPACE" => format!(
            r#"<path d="M29 25V34H121V25" stroke="{INK}" stroke-width="5" stroke-linejoin="round" stroke-linecap="round" fill="none"/>"#
        ),
        "ENTER" => format!(
            r#"<path d="M74 18V30H32M42 20 32 30 42 40" stroke="{INK}" stroke-width="5" stroke-linejoin="round" stroke-linecap="round" fill="none"/>"#
        ),
        "SHIFT" => format!(
            r#"<path d="M53 12 35 30H45V42H61V30H71Z" stroke="{INK}" stroke-width="4" stroke-linejoin="round" fill="none"/>"#
        ),
        _ => word(
            label,
            center,
            28.,
            if label.chars().count() == 1 { 25. } else { 14. },
            INK,
        ),
    };
    let paths = format!(
        r##"<rect x="3" y="4" width="{body}" height="57" rx="13" fill="#bc7951" stroke="{INK}" stroke-width="5"/>
        <rect x="6" y="5" width="{face}" height="47" rx="10" fill="{IVORY}" stroke="{INK}" stroke-width="3"/>
        <path d="M13 15Q13 11 18 11H{rail}" stroke="#fffdf1" stroke-width="3" fill="none" stroke-linecap="round"/>{symbol}"##
    );
    Glyph { width, paths }
}

pub fn mouse(button: &str) -> Glyph {
    // Paint the full quadrant under the shell outline, seams and wheel.
    // Both buttons share the same corner and meet at the mouse center.
    let shell = r#"x="7" y="3" width="50" height="58" rx="22""#;
    let quadrant = r##"<path fill="#e4522b" d="M7 32V25A22 22 0 0 1 29 3H32V32Z"/>"##;
    let (face, wheel) = match button {
        "LEFT" => (quadrant.to_owned(), ""),
        "RIGHT" => (
            format!(r#"<g transform="translate(64 0) scale(-1 1)">{quadrant}</g>"#),
            "",
        ),
        _ => (
            String::new(),
            r##"<rect x="28" y="16" width="8" height="16" rx="4" fill="#e4522b"/>"##,
        ),
    };
    // Leave the top edge clear when the wheel has scroll arrows.
    let (wheel_offset, arrows) = if button == "WHEEL" {
        (
            3,
            r##"<path d="M25 11 32 5 39 11M25 37 32 43 39 37" stroke="#f36b42" stroke-width="4" stroke-linejoin="round" stroke-linecap="round" fill="none"/>"##,
        )
    } else {
        (0, "")
    };
    let paths = format!(
        r##"<rect {shell} fill="{IVORY}"/>{face}
      <rect {shell} fill="none" stroke="{INK}" stroke-width="5"/>
      <path d="M32 4V23M8 32H56" stroke="{INK}" stroke-width="3"/>
      <g transform="translate(0 {wheel_offset})">
        <rect x="26" y="14" width="12" height="20" rx="6" fill="{INK}"/>
        {wheel}{arrows}
      </g>"##
    );
    Glyph { width: 64, paths }
}

pub fn xbox(button: &str) -> Glyph {
    if matches!(button, "LB" | "RB" | "LT" | "RT") {
        let label = word(button, 37., 32., 18., IVORY);
        return Glyph {
            width: 74,
            paths: format!(
                r##"<rect x="3" y="9" width="68" height="46" rx="16" fill="{INK}" stroke="{IVORY}" stroke-width="4"/>{label}"##
            ),
        };
    }
    let color = match button {
        "A" => "#8ee086",
        "B" => "#ff7564",
        "X" => "#78c5ff",
        "Y" => "#ffd360",
        _ => IVORY,
    };
    let symbol = match button {
        "MENU" => {
            format!(r#"<path d="M19 23H45M19 32H45M19 41H45" stroke="{IVORY}" stroke-width="4"/>"#)
        }
        "DPAD" => format!(r#"<path d="M26 13H38V26H51V38H38V51H26V38H13V26H26Z" fill="{IVORY}"/>"#),
        "VIEW" => format!(
            r#"<path d="M34 25V19H15V35H21M25 27H46V44H25Z" fill="none" stroke="{IVORY}" stroke-width="3"/>"#
        ),
        _ => word(button, 32., 32., 25., color),
    };
    Glyph {
        width: 64,
        paths: format!(
            r##"<circle cx="32" cy="32" r="31" fill="{INK}"/><circle cx="32" cy="32" r="27" fill="{INK}" stroke="{color}" stroke-width="3"/>{symbol}"##
        ),
    }
}

pub fn collection() -> Vec<(String, Glyph)> {
    let mut items = vec![];
    let keys = "ABCDEFGHIJKLMNOPQRSTUVWXYZÑ0123456789"
        .chars()
        .map(|c| c.to_string())
        .chain((1..=12).map(|i| format!("F{i}")))
        .chain(
            [
                "UP", "DOWN", "LEFT", "RIGHT", "RETURN", "SPACEBAR", "SPACE", "ENTER", "SHIFT",
                "ESC", "TAB", "CTRL", "ALT", "DEL", "INS", "HOME", "END", "BACK", "PGUP", "PGDN",
            ]
            .map(String::from),
        );
    for label in keys {
        items.push((format!("key-{label}"), key(&label)));
    }
    for label in ["LEFT", "RIGHT", "MIDDLE", "WHEEL"] {
        items.push((format!("mouse-{label}"), mouse(label)));
    }
    for label in [
        "A", "B", "X", "Y", "DPAD", "MENU", "VIEW", "LB", "RB", "LT", "RT",
    ] {
        items.push((format!("xbox-{label}"), xbox(label)));
    }
    for name in crate::symbols::bindings(crate::controls::Device::DualSense)
        .into_iter()
        .chain(["fret-green", "fret-red", "fret-blue", "fret-yellow"])
    {
        if !items.iter().any(|(existing, _)| existing == name)
            && let Some(symbol) = crate::symbols::artwork(name)
        {
            items.push((name.to_owned(), symbol));
        }
    }
    items.extend(crate::guitar::catalog());
    items
}
