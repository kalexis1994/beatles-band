//! Physical buttons use the selected device's artwork, never the last
//! controller that happened to move the cursor.
use input_prompts::{
    controls::Device,
    glyphs::{self, Glyph},
    symbols,
};

pub(super) fn button(device: Device, bit: u16) -> Glyph {
    let (xbox, playstation) = match bit {
        1 => ("VIEW", "CREATE"),
        2 => ("LS", "L3"),
        4 => ("RS", "R3"),
        8 => ("MENU", "OPTIONS"),
        16 | 32 | 64 | 128 => return direction(bit),
        256 => ("LT", "L2"),
        512 => ("RT", "R2"),
        1024 => ("LB", "L1"),
        2048 => ("RB", "R1"),
        4096 => ("Y", "TRIANGLE"),
        8192 => ("B", "CIRCLE"),
        16384 => ("A", "CROSS"),
        32768 => ("X", "SQUARE"),
        _ => {
            return Glyph {
                width: 64,
                paths: String::new(),
            };
        }
    };
    if device == Device::DualSense {
        symbols::playstation(playstation)
    } else {
        glyphs::xbox(xbox)
    }
}

fn direction(bit: u16) -> Glyph {
    let angle = (bit.trailing_zeros() - 4) * 90;
    Glyph {
        width: 64,
        paths: format!(
            r##"<g transform="rotate({angle} 32 32)"><path d="M20 3H44V20H61V44H44V61H20V44H3V20H20Z" stroke="#fff1cb" stroke-width="3" stroke-linejoin="round" fill="#182030"/><path d="M22 26L32 9L42 26H36V34H28V26Z" fill="#ffda32"/></g>"##
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_physical_button_has_a_distinct_glyph_within_its_family() {
        for family in [Device::Xbox, Device::DualSense] {
            let mut seen = std::collections::HashSet::new();
            for index in 0..16 {
                let glyph = button(family, 1 << index);
                assert!(!glyph.paths.is_empty());
                assert!(seen.insert(glyph.paths));
            }
        }
    }
}
