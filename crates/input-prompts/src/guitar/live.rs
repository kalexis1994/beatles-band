//! A Live neck has three columns with a black pick above a white one.
use instrument_layout::Mode;
pub(super) fn glyph(slot: usize) -> String {
    const INK: &str = "#101010";
    const CREAM: &str = "#ffffff";
    let mut svg = format!(
        r#"<rect x="1" y="6" width="62" height="52" rx="9" fill="{INK}" stroke="{CREAM}" stroke-width="2"/>"#
    );
    for index in 0..6 {
        let active = Mode::GuitarLive.five_fret().buttons()[slot] == index;
        let x = 12 + index % 3 * 20;
        let (y, sign) = if index < 3 { (20, -1) } else { (43, 1) };
        let fill = if index == 2 {
            "#303030"
        } else if index < 3 {
            INK
        } else {
            CREAM
        };
        let edge = if active {
            CREAM
        } else if index == 2 {
            "#525252"
        } else {
            "#959595"
        };
        let (scale, stroke) = if active { (1., 3) } else { (0.73, 2) };
        svg += &format!(
            r#"<path transform="translate({x} {y}) scale({scale} {sign})" d="M-8 -5 Q-8 -9 0 -9 Q8 -9 8 -5 Q8 1 0 9 Q-8 1 -8 -5Z" fill="{fill}" stroke="{edge}" stroke-width="{stroke}" stroke-linejoin="round"/>"#
        );
        if active {
            let dot = if index < 3 { CREAM } else { INK };
            svg += &format!(r##"<circle cx="{x}" cy="{y}" r="4.4" fill="{dot}"/>"##);
        }
    }
    svg
}
