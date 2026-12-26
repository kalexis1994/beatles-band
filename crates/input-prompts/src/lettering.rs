//! Geometric, round-ended lettering in a 10 by 14 unit design grid.
//! Paths keep controller labels independent of the host's installed fonts.

fn outline(letter: char) -> &'static str {
    match letter {
        'A' | 'Á' => "M0 14 4.6 0H5.4L10 14M2 9H8",
        'B' => "M0 0H5.5C11 0 11 6.6 5.5 6.6H0H6C11.5 6.6 11.5 14 6 14H0Z",
        'C' => "M10 2Q8 0 5.5 0C-2 0 -2 14 5.5 14Q8.5 14 10 12",
        'D' => "M0 0H4C12 0 12 14 4 14H0Z",
        'E' => "M9 0H0V14H9M0 6.7H7",
        'F' => "M9 0H0V14M0 6.7H7",
        'G' => "M10 2Q8 0 5.5 0C-2 0 -2 14 5.5 14Q8 14 10 12V7.5H6",
        'H' => "M0 0V14M10 0V14M0 7H10",
        'I' => "M2 0H8M5 0V14M2 14H8",
        'J' => "M2 0H9V9C9 15 2 16 0 11",
        'K' => "M0 0V14M9 0 0 8.8M4 5 10 14",
        'L' => "M0 0V14H9",
        'M' => "M0 14V0L5 8 10 0V14",
        'N' | 'Ñ' => "M0 14V0L10 14V0",
        'O' | '0' => "M5 0C-2 0 -2 14 5 14S12 0 5 0Z",
        'P' => "M0 14V0H5.5C11.5 0 11.5 8 5.5 8H0",
        'Q' => "M5 0C-2 0 -2 14 5 14S12 0 5 0ZM6 10 10 14",
        'R' => "M0 14V0H5.5C11.5 0 11.5 7.5 5.5 7.5H0M5 7.5 10 14",
        'S' => "M9.5 2C6 -2 0 0 0.6 4Q1 6 5 7C14 9 8.5 17 0 12",
        'T' => "M0 0H10M5 0V14",
        'U' => "M0 0V9C0 16 10 16 10 9V0",
        'V' => "M0 0 5 14 10 0",
        'W' => "M0 0 1.5 14 5 6 8.5 14 10 0",
        'X' => "M0 0 10 14M10 0 0 14",
        'Y' => "M0 0 5 7 10 0M5 7V14",
        'Z' => "M0 0H10L0 14H10",
        '1' => "M1 3 5 0V14M1 14H9",
        '2' => "M0 3C2 -2 10 -1 9.5 4Q9.5 6 6 9L0 14H10",
        '3' => "M1 0H9L4 6H5C12 6 11 14 5 14Q2 14 0 12",
        '4' => "M7 14V0L0 10H10",
        '5' => "M9 0H1L0.5 6C13 2 12 18 0 13",
        '6' => "M8 0Q0 4 0 10C0 16 10 16 10 10S1 4 0 10",
        '7' => "M0 0H10L3 14",
        '8' => "M5 6.5C-1 6.5 -1 0 5 0S11 6.5 5 6.5C-1.7 6.5 -1.7 14 5 14S11.7 6.5 5 6.5",
        '9' => "M2 14Q10 10 10 4C10 -2 0 -2 0 4S9 10 10 4",
        _ => "",
    }
}

pub fn word(label: &str, center_x: f32, center_y: f32, height: f32, ink: &str) -> String {
    let scale = height / 14.;
    let width = label.chars().count() as f32 * 15. - 5.;
    let x = center_x - width * scale / 2.;
    let y = center_y - height / 2.;
    let mut svg = format!(
        r#"<g transform="translate({x} {y}) scale({scale})" fill="none" stroke="{ink}" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round">"#
    );
    for (index, letter) in label.chars().enumerate() {
        let accent = match letter {
            'Ñ' => "M1 -3Q3 -5 5 -3T9 -3",
            'Á' => "M4 -3 7 -5",
            '0' => "M2 12 8 2",
            _ => "",
        };
        let offset = 15 * index;
        let path = outline(letter);
        svg.push_str(&format!(
            r#"<path transform="translate({offset} 0)" d="{path}{accent}"/>"#
        ));
    }
    svg.push_str("</g>");
    svg
}
