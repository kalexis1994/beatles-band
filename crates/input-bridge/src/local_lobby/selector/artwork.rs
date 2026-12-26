//! Vector artwork and localized labels for the local Quickplay selector.
use super::{Direction, ROLES, Status, Target, View, markers::Marker};
use crate::ui_locale::Labels;

const PAPER: &str = "#fff2d2";
const INK: &str = "#111831";
const GOLD: &str = "#ffd657";

pub(super) fn text(x: usize, y: usize, size: usize, color: &str, label: &str) -> String {
    let label = label
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    format!(
        r#"<text x="{x}" y="{y}" font-size="{size}" font-family="Arial Black, Arial" font-weight="900" fill="{color}" text-anchor="middle">{label}</text>"#
    )
}

fn device(port: usize, labels: &Labels) -> String {
    if port == 0 {
        labels.pc_keyboard.to_string()
    } else {
        format!("{} {port}", labels.pc_gamepad)
    }
}

pub(super) fn svg(view: View, labels: &Labels) -> String {
    let mut out = String::from(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="1664" height="1024" viewBox="0 0 1664 1024">"#,
    );
    use band_lobby::PerformanceRole;
    for (i, role) in ROLES.iter().enumerate() {
        let name = match role {
            PerformanceRole::Guitar => &labels.guitar,
            PerformanceRole::Bass => &labels.bass,
            PerformanceRole::Drums => &labels.drum,
            PerformanceRole::Vocals => &labels.vocals,
        };
        let [x, cy] = view.anchors[i];
        let hover = view.hover == Some(Target::Role(*role));
        let selected = view.tokens.iter().flatten().any(|t| t.role == *role);
        out += &text(x, cy + 149, 34, if hover { GOLD } else { PAPER }, name);
        for marker in view.markers(i) {
            let (status, background) = match marker.token.status {
                Status::Ready => (&labels.seldiffpart_player_ready, "#85efae"),
                Status::Joining => (&labels.matchmaker_join_in, GOLD),
                Status::Occupied => (&labels.pc_taken, "#ff8875"),
                Status::Unavailable if *role == band_lobby::PerformanceRole::Vocals => {
                    (&labels.pc_no_mic, "#ff8875")
                }
                Status::Unavailable => (&labels.pc_unbound, "#ff8875"),
                Status::Disconnected => (&labels.pc_offline, "#ff8875"),
                Status::Selecting => (&labels.pc_choose, PAPER),
            };
            let y = marker.y;
            out += &format!(
                r#"<g transform="translate({x} {y})"><rect x="-126" y="-21" width="252" height="42" rx="21" fill="{background}"/><rect x="-122" y="-17" width="128" height="34" rx="17" fill="{INK}"/></g>"#
            );
            out += &text(x - 58, y + 7, 16, PAPER, &device(marker.port, labels));
            out += &text(
                x + 63,
                y + 7,
                if status.chars().count() > 8 { 14 } else { 17 },
                INK,
                status,
            );
            out += &arrows(&marker, x, view.hover);
        }
        if !selected && *role == PerformanceRole::Vocals {
            out += &text(x, cy + 197, 17, "#cac4c1", &labels.pc_mic_required);
        }
    }
    if view.can_start {
        out += &text(832, 625, 32, GOLD, &labels.pc_all_ready);
    } else if view.leader.is_none() {
        out += &text(832, 607, 25, GOLD, &labels.pc_join_hint);
    }
    for prompt in view.footer() {
        out += &prompt.svg(labels, view.hover);
    }
    out += "</svg>";
    out
}

fn arrows(marker: &Marker, x: usize, hover: Option<Target>) -> String {
    let mut out = String::new();
    for (direction, sign) in [(Direction::Left, -1), (Direction::Right, 1)] {
        if !marker.can_move(direction) {
            continue;
        }
        let color = if marker.port == 0 && hover == Some(Target::Move(direction)) {
            PAPER
        } else {
            GOLD
        };
        let y = marker.y;
        out += &format!(
            r#"<path transform="translate({x} {y}) scale({sign} 1)" d="M133 -4H139V-10L152 0L139 10V4H133Z" fill="{color}" stroke="{INK}" stroke-width="2" stroke-linejoin="round"/>"#
        );
    }
    out
}
