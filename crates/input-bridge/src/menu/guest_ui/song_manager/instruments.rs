//! Instrument medallions and rank meters for the song sheet.
use super::artwork::{PAPER, text};
use crate::ui_locale::Labels;
use song_library::Song;
use std::fmt::Write;

use super::super::instrument_font;
use band_lobby::PerformanceRole::{self, Bass, Drums, Guitar, Vocals};

const ROLES: [PerformanceRole; 4] = [Guitar, Drums, Bass, Vocals];
fn center(i: usize) -> [usize; 2] {
    [717 + i % 2 * 394, 514 + i / 2 * 117]
}

pub(super) fn draw_icons(image: &mut resvg::tiny_skia::Pixmap, song: &Song) {
    for (i, role) in ROLES.into_iter().enumerate() {
        instrument_font::draw(
            image,
            instrument_font::glyph(role, song.vocal_parts),
            center(i),
            98,
        );
    }
}

pub(super) fn meters(song: &Song, labels: &Labels) -> String {
    let r = &song.ranks;
    let mut svg = String::new();
    for (i, role) in ROLES.into_iter().enumerate() {
        let (label, rank, color) = match role {
            Guitar => (&labels.guitar, r.guitar, "#ffc448"),
            Drums => (&labels.drum, r.drums, "#ff7753"),
            Bass => (&labels.bass, r.bass, "#6bddbe"),
            Vocals => (&labels.vocals, r.vocals, "#fc9ab7"),
        };
        let [x, y] = center(i);
        svg += &text(x + 55, y - 7, 22, 199, PAPER, label);
        let amount = rank.filter(|n| *n > 0);
        svg += &text(
            x + 282,
            y - 7,
            22,
            62,
            color,
            &amount.map_or_else(|| "—".into(), |n| n.to_string()),
        );
        // Raw chart ranks are printed unchanged. Only the meter saturates at 500.
        let filled = usize::from(amount.unwrap_or_default().min(500)) * 274 / 500;
        let start = x + 55;
        let top = y + 7;
        for segment in 0..6 {
            let left = start + segment * 46;
            let width = filled.saturating_sub(segment * 46).min(41);
            let _ = write!(
                svg,
                r##"<rect x="{left}" y="{top}" width="41" height="19" rx="5" fill="#3d527a"/><rect x="{left}" y="{top}" width="{width}" height="19" rx="5" fill="{color}"/>"##
            );
        }
    }
    svg
}
