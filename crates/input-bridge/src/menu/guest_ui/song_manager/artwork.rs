//! The library and song sheet share a layered, scalloped stage and gold focus.
use super::{
    dialog::{Choice, Control, Dialog, Status},
    instruments,
};
use crate::{
    local_lobby::selector::{HEIGHT, WIDTH, panel_text},
    ui_locale::Labels,
};
use resvg::tiny_skia::{FilterQuality, Pixmap, PixmapPaint, PixmapRef, Transform};
use song_library::{Cover, Song};
use std::fmt::Write;

pub(super) const PAPER: &str = "#fff2cb";
const SEA: &str = "#78e0d6";
const GOLD: &str = "#ffdb51";
const INK: &str = "#09183e";
const SLEEVE: (usize, usize, usize) = (239, 275, 398);

pub(super) fn text(
    x: usize,
    y: usize,
    size: usize,
    width: usize,
    color: &str,
    label: &str,
) -> String {
    let limit = width / 13;
    let mut short = label.chars().take(limit).collect::<String>();
    if short.len() < label.len() {
        short.push('…')
    }
    let size = size.min(width * 5 / (short.chars().count().max(1) * 4));
    panel_text(x, y, size, color, &short).replace("text-anchor=\"middle\"", "text-anchor=\"start\"")
}

pub(in crate::menu) fn frame(title: &str) -> String {
    let mut svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{WIDTH}" height="{HEIGHT}">
    <defs>
    <linearGradient id="sea" x1="0%" y1="0%" x2="28%" y2="100%">
    <stop stop-color="#173d78"/><stop offset=".58" stop-color="#0a2052"/><stop offset="1" stop-color="#090d39"/>
    </linearGradient>
    <g id="flower">"##
    );
    for i in 0..10 {
        let _ = write!(
            svg,
            r##"<ellipse cy="-22" rx="9" ry="19" transform="rotate({})"/>"##,
            36 * i
        );
    }
    svg += r##"<circle r="11" fill="#ffcb43"/><circle r="5" fill="#fff9d8"/></g></defs>
    <g xmlns:xlink="http://www.w3.org/1999/xlink">"##;
    for (width, color) in [
        (100, "#070735"),
        (76, "#172a88"),
        (52, "#096599"),
        (30, "#0d979e"),
    ] {
        let _ = write!(
            svg,
            r##"<rect x="122" y="117" width="1420" height="784" rx="72" fill="{color}" stroke="{color}" stroke-width="{width}" stroke-linecap="round" stroke-dasharray="1 46"/>"##
        );
    }
    svg += r##"<rect x="122" y="117" width="1420" height="784" rx="72" fill="url(#sea)"/>
    <path d="M124 475Q390 60 1000 119H194Q124 119 124 190Z" fill="#165790" opacity=".43"/>
    <path d="M133 823Q446 651 834 807T1532 719V830Q1532 900 1460 900H202Q133 900 133 823" fill="#0b4464"/>
    <path d="M133 840Q400 693 832 841T1532 773V830Q1532 900 1460 900H202Q140 900 133 840" fill="#12617a"/>
    <path d="M139 855Q424 730 832 862T1527 826Q1527 900 1460 900H202Q165 900 139 855" fill="#0b8186"/>
    <path d="M217 201H1447" fill="none" stroke="#68c7cf" stroke-width="3"/>
    <g fill="#82ebdd"><use xlink:href="#flower" transform="translate(249 156) scale(.75)"/><use xlink:href="#flower" transform="translate(1415 156) scale(.75)"/></g>"##;
    for (x, scale) in [(250, 1), (1414, -1)] {
        let _ = write!(
            svg,
            r##"<g transform="translate({x} 854) scale({scale} 1)">
        <path d="M-63 -32C-40 70 31 -9 76 -17S145 30 100 32C62 33 74 -6 99 9" stroke="#7de3ce" fill="none" stroke-width="7"/>
        <use xlink:href="#flower" fill="#4299db" transform="translate(43 -8) scale(.72)"/>
        <use xlink:href="#flower" fill="#f9945a" transform="translate(-57 -36) scale(.57)"/>
        <use xlink:href="#flower" fill="#fff1cb"/></g>"##
        );
    }
    svg += &panel_text(
        832,
        173,
        44.min(1210 / title.chars().count().max(1)),
        PAPER,
        title,
    );
    svg
}

fn sleeve(x: usize, y: usize, size: usize) -> String {
    let scale = size as f32 / 100.;
    format!(
        r##"<g transform="translate({x} {y}) scale({scale})">
    <rect width="100" height="100" fill="#192559" stroke="#fff3cd" stroke-width="2"/>
    <g transform="translate(50 50)"><circle r="42" fill="#050927" stroke="#54cdbd"/>
    <circle r="34" fill="none" stroke="#234377"/><circle r="29" fill="none" stroke="#234377"/>
    <circle r="16" fill="#ee6653"/><circle r="10" fill="#ffcd51"/><circle r="3" fill="#fff2cb"/></g></g>"##
    )
}

fn sheet(song: &Song, labels: &Labels, removing: bool) -> String {
    let (x, y, size) = SLEEVE;
    let mut svg = sleeve(x, y, size);
    let width = if song.duration_ms.is_some() { 600 } else { 740 };
    svg += &text(692, 333, 60, width, PAPER, &song.title);
    if let Some(ms) = song.duration_ms {
        svg += &text(
            1314,
            333,
            36,
            138,
            GOLD,
            &format!("{}:{:02}", ms / 60000, ms / 1000 % 60),
        );
    }
    svg += r##"<path d="M692 356H1430" stroke="#6987a7" stroke-width="3"/>"##;
    svg += &text(693, 407, 33, 612, SEA, &song.album);
    if let Some(year) = song.year {
        svg += &text(1320, 407, 32, 112, PAPER, &year.to_string())
    }
    if removing {
        svg += &text(694, 538, 37, 712, GOLD, &labels.pc_remove_question);
        svg += &text(694, 591, 26, 710, PAPER, &labels.pc_remove_copy);
    } else {
        svg += &instruments::meters(song, labels);
        if let Some(n) = song.vocal_parts {
            svg += &text(
                692,
                715,
                23,
                640,
                SEA,
                &format!("{}  ·  {n}", labels.pc_vocal_parts),
            );
        }
    }
    svg
}

fn row(c: Control, song: &Song, focused: bool) -> String {
    let y = c.y;
    let fill = if focused { GOLD } else { "#102753" };
    let ink = if focused { INK } else { PAPER };
    let mut svg = format!(
        r#"<rect x="{}" y="{}" width="{}" height="{}" rx="18" fill="{fill}"/>"#,
        c.x,
        y + 2,
        c.width,
        c.height - 4
    );
    svg += &sleeve(c.x + 17, y + 10, 60);
    svg += &text(303, y + 51, 31, 538, ink, &song.title);
    let album_color = if focused { INK } else { SEA };
    let album = &song.album;
    let split = album
        .char_indices()
        .filter(|(_, c)| c.is_whitespace())
        .min_by_key(|(offset, _)| offset.abs_diff(album.len() / 2));
    if album.chars().count() > 24
        && let Some((offset, _)) = split
    {
        let (first, second) = album.split_at(offset);
        svg += &text(869, y + 34, 21, 408, album_color, first);
        svg += &text(869, y + 60, 21, 408, album_color, second.trim_start());
    } else {
        svg += &text(869, y + 49, 25, 408, album_color, album);
    }
    if let Some(year) = song.year {
        svg += &text(1300, y + 49, 25, 94, ink, &year.to_string())
    }
    svg += &text(1412, y + 52, 32, 42, ink, "›");
    svg
}

impl Dialog {
    pub(crate) fn svg(&self, labels: &Labels) -> String {
        let mut svg = frame(
            if matches!(
                self.status,
                Status::Catalog | Status::ConfirmRestart | Status::RestartFailed
            ) {
                &labels.pc_song_manager
            } else {
                &labels.pc_song_list
            },
        );
        if let Some(song) = &self.song {
            svg += &sheet(song, labels, self.status == Status::ConfirmRemoval);
            let notice = match self.status {
                Status::Unavailable => Some(&labels.pc_chart_unavailable),
                Status::PreparationFailed => Some(&labels.pc_chart_failed),
                Status::PendingCheck => Some(&labels.pc_chart_pending),
                _ => None,
            };
            if let Some(message) = notice {
                if self.status == Status::Unavailable
                    && let Some(id) = &song.chart_title_id
                {
                    let editions = format!(
                        "{}  {}    ·    {}  {}",
                        labels.pc_chart_source,
                        id,
                        labels.pc_chart_game,
                        crate::song_content::game_title_id()
                    );
                    svg += &panel_text(438, 712, 18, PAPER, &editions);
                }
                svg += &panel_text(832, 751, 24, GOLD, message);
            }
        } else if self.status == Status::Catalog && !self.entries.is_empty() {
            for (x, label) in [
                (303, &labels.pc_song_title),
                (869, &labels.pc_song_album),
                (1300, &labels.pc_song_year),
            ] {
                svg += &text(x, 235, 21, 162, SEA, label)
            }
            let count = self.entries.len();
            svg += &panel_text(
                832,
                if self.refresh_required { 222 } else { 881 },
                22,
                PAPER,
                &format!("{} – {}  /  {count}", self.first + 1, self.last()),
            );
        } else {
            let message = match self.status {
                Status::Catalog => &labels.pc_empty_songs,
                Status::ConfirmRestart => &labels.pc_song_refresh,
                Status::RestartFailed => &labels.pc_restart_failed,
                Status::Refreshing => &labels.pc_song_scanning,
                Status::Checking => &labels.pc_check_song,
                Status::Saving => &labels.pc_save_song,
                Status::Duplicate => &labels.pc_duplicate_song,
                Status::Archive => &labels.pc_bad_zip,
                Status::Descriptor => &labels.pc_bad_song,
                Status::Assets => &labels.pc_bad_assets,
                Status::TooLarge => &labels.pc_large_song,
                Status::Storage => &labels.pc_song_io,
                _ => &labels.pc_song_wait,
            };
            svg += &sleeve(756, 320, 152);
            svg += &panel_text(
                832,
                575,
                42.min(1360 / message.chars().count().max(1)),
                PAPER,
                message,
            );
        }
        if self.status == Status::Catalog && self.refresh_required {
            svg += &panel_text(
                832,
                881,
                22.min(1100 / labels.pc_song_apply.chars().count().max(1)),
                GOLD,
                &labels.pc_song_apply,
            );
        }
        for c in self.controls() {
            let selected = c.choice == self.choice;
            let (fill, ink) = if selected {
                (GOLD, INK)
            } else {
                ("#214584", PAPER)
            };
            let label = match c.choice {
                Choice::Song(index) => {
                    svg += &row(c, self.entries[index].song(), selected);
                    continue;
                }
                Choice::Previous | Choice::Next => {
                    let direction = if c.choice == Choice::Next { 1 } else { -1 };
                    let _ = write!(
                        svg,
                        r#"<path d="M-12 -22L16 0L-12 22Z" transform="translate({} {}) scale({direction} 1)" fill="{}"/>"#,
                        c.x + c.width / 2,
                        c.y + c.height / 2,
                        if selected { GOLD } else { PAPER }
                    );
                    continue;
                }
                Choice::Restart => &labels.pc_restart_now,
                Choice::Later => &labels.pc_restart_later,
                Choice::Back => &labels.pc_midi_back,
                Choice::Browse | Choice::Add => &labels.pc_add_song,
                Choice::Remove | Choice::ConfirmRemoval => &labels.pc_remove_song,
                Choice::Cancel => &labels.pc_cancel_capture,
                Choice::Close => &labels.pc_close_song,
            };
            let _ = write!(
                svg,
                r#"<rect x="{}" y="{}" width="{}" height="{}" rx="36" fill="{fill}" stroke="{ink}" stroke-width="2"/>"#,
                c.x, c.y, c.width, c.height
            );
            svg += &panel_text(
                c.x + c.width / 2,
                c.y + 46,
                27.min(434 / label.chars().count().max(1)),
                ink,
                label,
            );
        }
        svg + "</g></svg>"
    }

    pub(crate) fn draw_assets(&self, image: &mut Pixmap) {
        if self.status != Status::ConfirmRemoval
            && let Some(song) = &self.song
        {
            instruments::draw_icons(image, song);
        }
        let mut draw = |cover: &Cover, (x, y, size): (usize, usize, usize)| {
            let bytes = cover.pixels();
            let Some(source) = PixmapRef::from_bytes(&bytes, cover.side(), cover.side()) else {
                return;
            };
            let scale = size as f32 / cover.side() as f32;
            let paint = PixmapPaint {
                quality: FilterQuality::Bilinear,
                ..Default::default()
            };
            image.draw_pixmap(
                0,
                0,
                source,
                &paint,
                Transform::from_row(scale, 0., 0., scale, x as f32, y as f32),
                None,
            );
        };
        if let Some(cover) = self.song.as_ref().and_then(|song| song.cover.as_ref()) {
            draw(cover, SLEEVE)
        }
        for c in self.controls() {
            if let Choice::Song(i) = c.choice
                && let Some(cover) = &self.entries[i].song().cover
            {
                draw(cover, (c.x + 17, c.y + 10, 60));
            }
        }
    }
}
