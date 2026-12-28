use super::history::{BUDGET_MS, WINDOW};
use std::fmt::Write;

// Keep every sample. Frame stalls above the visible range retain a marker
// and the measured peak remains visible in the expanded readout.
pub(super) fn draw(svg: &mut String, times: &[f32], top: f32, height: f32) {
    let floor = top + height;
    let x = |i: usize| 20. + 304. * (WINDOW - times.len() + i) as f32 / (WINDOW - 1) as f32;
    let y = |ms: f32| floor - height * (ms / (BUDGET_MS * 2.5)).min(1.);
    let target = y(BUDGET_MS);
    let _ = write!(
        svg,
        r##"<path d="M20 {target}H324" fill="none" stroke="#fff2cf" stroke-opacity=".37" stroke-dasharray="4 4"/>"##
    );
    let mut path = String::new();
    for (i, ms) in times.iter().enumerate() {
        let _ = write!(
            path,
            "{} {:.1} {:.1}",
            if i == 0 { "M" } else { "L" },
            x(i),
            y(*ms)
        );
    }
    let start = x(0);
    let _ = write!(
        svg,
        r##"<path d="{path} V{floor}H{start}Z" fill="url(#wash)"/><path d="{path}" stroke="url(#heat)" fill="none" stroke-width="2.1" stroke-linejoin="round" stroke-linecap="round"/>"##
    );
    for (i, ms) in times
        .iter()
        .enumerate()
        .filter(|(_, ms)| **ms >= 1.5 * BUDGET_MS)
    {
        let _ = write!(
            svg,
            r##"<circle cx="{:.1}" cy="{:.1}" r="3.1" fill="#ff764c" stroke="#fff1c9" stroke-width="1"/>"##,
            x(i),
            y(*ms)
        );
    }
}
