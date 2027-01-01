//! Vector artwork and localized labels for the local Quickplay selector.
use super::{Direction, ROLES, Status, Target, View, markers::Marker};
use crate::ui_locale::Labels;

const PAPER: &str = "#fff2d2";
const INK: &str = "#111831";
const GOLD: &str = "#ffd657";

pub(crate) fn text(x: usize, y: usize, size: usize, color: &str, label: &str) -> String {
    let label = label
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    format!(
        r#"<text x="{x}" y="{y}" font-size="{size}" font-family="Arial Black, Arial" font-weight="900" fill="{color}" text-anchor="middle">{label}</text>"#
    )
}

fn device(marker: &Marker, x: usize, number: usize, labels: &Labels) -> String {
    use input_prompts::device_icons::DeviceIcon;
    let icon = marker.token.icon;
    let port = marker.port;
    let name = match icon {
        DeviceIcon::Keyboard => labels.pc_keyboard.to_string(),
        DeviceIcon::Xbox | DeviceIcon::DualSense => format!("{} {port}", labels.pc_gamepad),
        DeviceIcon::Drums => format!("{} {port}", labels.drum),
        DeviceIcon::Guitar(_) => format!("{} {port}", labels.guitar),
        DeviceIcon::Midi => format!("MIDI {number}"),
    };
    let size = if name.chars().count() > 8 {
        13
    } else if name.chars().count() == 8 {
        14
    } else {
        16
    };
    let y = marker.y;
    let symbol = icon.svg();
    let mut group = format!(
        r#"<g transform="translate({} {}) scale(.375)">{symbol}</g>"#,
        x - 113,
        y - 12
    );
    group += &text(x - 31, y + 6, size, PAPER, &name);
    group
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
        let hover = view.hover == Some(Target::Role(*role))
            || (*role == PerformanceRole::Vocals && view.vocals.focused());
        out += &text(x, cy + 149, 34, if hover { GOLD } else { PAPER }, name);
        if *role == PerformanceRole::Vocals {
            out += &view.vocals.svg([x, cy], labels, view.hover);
        }
        for marker in view.markers(i) {
            let (status, background) = match marker.token.status {
                Status::Ready => (&labels.seldiffpart_player_ready, "#85efae"),
                Status::Joining => (&labels.matchmaker_join_in, GOLD),
                Status::Occupied => (&labels.pc_taken, "#ff8875"),
                Status::Unavailable => (&labels.pc_unbound, "#ff8875"),
                Status::Disconnected => (&labels.pc_offline, "#ff8875"),
                Status::Selecting => (&labels.pc_choose, PAPER),
            };
            let y = marker.y;
            out += &format!(
                r#"<g transform="translate({x} {y})"><rect x="-126" y="-21" width="252" height="42" rx="21" fill="{background}"/><rect x="-122" y="-17" width="139" height="34" rx="17" fill="{INK}"/></g>"#
            );
            let number = view.hints[marker.port].map_or(marker.port, |source| source.number.get());
            out += &device(&marker, x, number, labels);
            out += &text(
                x + 69,
                y + 7,
                if status.chars().count() > 8 { 14 } else { 17 },
                INK,
                status,
            );
            out += &arrows(&marker, x, view.hover);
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
        crate::display_art::triangle(
            &mut out,
            [x as i32 + sign * 143, marker.y as i32],
            19,
            direction == Direction::Right,
            color,
        );
    }
    out
}
