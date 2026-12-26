use crate::{
    controls::Device,
    glyphs::{IVORY, key, mouse, xbox},
    lettering::word,
};

/// Compact transient legend for navigation. Every label is a path.
pub fn legend(device: Device) -> String {
    let symbols = match device {
        Device::Keyboard => [key("ENTER"), key("ESC"), key("SPACE")],
        Device::Mouse => [mouse("LEFT"), mouse("RIGHT"), mouse("MIDDLE")],
        Device::Xbox => [xbox("A"), xbox("B"), xbox("MENU")],
    };
    let mut svg = String::from(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="590" height="72" viewBox="0 0 590 72">
    <rect x="2" y="2" width="586" height="68" rx="33" fill="#151c2c" fill-opacity=".96" stroke="#fff1cb" stroke-width="2"/>
    <path d="M210 20V52M374 20V52" stroke="#726855" stroke-width="1.5"/>"##,
    );
    for (symbol, (x, center, label)) in symbols.iter().zip([
        (61., 151., "ACEPTAR"),
        (253., 320., "ATRÁS"),
        (443., 533., "INICIO"),
    ]) {
        let left = x - symbol.width as f32 * 0.31;
        svg.push_str(&format!(
            r#"<g transform="translate({left} 16.16) scale(.62)">{}</g>"#,
            symbol.paths
        ));
        svg.push_str(&word(label, center, 36., 12., IVORY));
    }
    svg.push_str("</svg>");
    svg
}
