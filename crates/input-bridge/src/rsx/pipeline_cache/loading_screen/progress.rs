//! Draw the changing strip in the disc artwork's 1920 × 1080 design space.
use super::Labels;
use std::fmt::Write;

pub(super) fn status(labels: &Labels, percent: Option<usize>) -> String {
    let title = match percent {
        Some(0..=99) => &labels.pc_prepare_shaders,
        _ => &labels.pc_starting_game,
    };
    let mut svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="960" height="180">
        <defs>
          <path id="star" d="M0-16Q1-1 13 0Q1 1 0 16Q-1 1-13 0Q-1-1 0-16" fill="#fff5cc"/>
          <g id="sparkles">
            <use href="#star"/><use href="#star" transform="translate(-23 -12) scale(.44)"/>
            <use href="#star" transform="translate(-29 8) scale(.28)"/>
          </g>
        </defs>
        <g text-anchor="middle" font-family="Arial Black, Arial" font-weight="900">
        <text x="480" y="57" font-size="40" fill="#090a19" opacity=".8">{title}</text>
        <text x="480" y="53" font-size="40" fill="#fff9df">{title}</text>"##
    );
    if let Some(percent) = percent {
        bar(&mut svg, percent.min(100));
    } else {
        svg.push_str(r##"<use href="#sparkles" transform="translate(480 94)"/>"##);
    }
    svg.push_str("</g></svg>");
    svg
}

fn bar(svg: &mut String, percent: usize) {
    let width = percent * 7;
    let tip = 130 + width;
    let rotation = percent * 3;
    let _ = write!(
        svg,
        r##"
        <defs>
          <clipPath id="track"><rect x="130" y="88" width="700" height="22" rx="11"/></clipPath>
          <path id="petal" d="M0 0C-5-7-9-22 0-22S5-7 0 0" stroke="#e88212" stroke-width="1.5"/>
        </defs>
        <use href="#sparkles" transform="translate(84 99)"/>
        <use href="#sparkles" transform="translate(876 99) scale(-1 1)"/>
        <rect x="125" y="86" width="710" height="31" rx="15.5" fill="#050820"/>
        <rect x="126" y="84" width="708" height="30" rx="15" fill="#101838" stroke="#ffeab2" stroke-width="2"/>
        <g clip-path="url(#track)">
          <rect x="130" y="88" width="700" height="22" fill="#334376"/>
          <rect x="130" y="88" width="{width}" height="22" fill="#ec651f"/>
          <rect x="130" y="88" width="{width}" height="16" fill="#ffab18"/>
          <rect x="130" y="88" width="{width}" height="10" fill="#ffe337"/>
          <rect x="130" y="88" width="{width}" height="4" fill="#fff3a0"/>
        </g>
        <g transform="translate({tip} 99) rotate({rotation})">"##
    );
    for angle in (0..360).step_by(45) {
        let color = if angle % 90 == 0 {
            "#fff7cc"
        } else {
            "#ffde35"
        };
        let _ = write!(
            svg,
            r##"<use href="#petal" transform="rotate({angle})" fill="{color}"/>"##
        );
    }
    let _ = write!(
        svg,
        r##"<circle r="8" fill="#ee641c" stroke="#ffce26" stroke-width="3"/></g>
        <text x="480" y="164" font-size="34" fill="#090a19">{percent}%</text>
        <text x="480" y="161" font-size="34" fill="#ffdf39">{percent}%</text>"##
    );
}
