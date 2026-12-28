//! Vocal controls use the same anchor and local layout for SVG, hit testing
//! and meter fills. The cached artwork never includes changing audio levels.
use super::{Direction, PORT_COUNT, Target, artwork::text};
use crate::local_lobby::microphones::{Command, Focus, LIMIT, Selection};
use crate::ui_locale::Labels;
use microphone_input::EndpointId;

const PAPER: &str = "#fff2d2";
const GOLD: &str = "#ffd657";
const INK: &str = "#111831";
const NAME_LENGTH: usize = 18;
#[cfg(test)]
mod tests;

#[derive(Clone, Copy, PartialEq, Eq)]
struct Row {
    id: EndpointId,
    name: [char; NAME_LENGTH],
    connected: bool,
    switches: [Option<Command>; 2],
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Panel {
    rows: [Option<Row>; LIMIT],
    add: Option<Command>,
    focus: [Option<Focus>; PORT_COUNT],
}

#[derive(Clone, Copy)]
struct Layout {
    x: usize,
    y: usize,
}

impl Layout {
    fn new([x, y]: [usize; 2], index: usize) -> Self {
        Self {
            x,
            y: y + 193 + index * 56,
        }
    }

    fn hit(self, x: f32, y: f32, offset: i32, half_width: f32) -> bool {
        (x - self.x as f32 - offset as f32).abs() < half_width && (y - self.y as f32).abs() <= 24.
    }
}

fn short_name(name: &str) -> [char; NAME_LENGTH] {
    // Windows often prefixes the hardware name with a localized device type.
    let name = name.trim();
    let name = name
        .split_once(" (")
        .and_then(|(_, n)| n.strip_suffix(')'))
        .filter(|n| !n.is_empty())
        .unwrap_or(name);
    let mut chars = name.chars().filter(|c| !c.is_control());
    let mut result = std::array::from_fn(|_| chars.next().unwrap_or(' '));
    if chars.next().is_some() {
        result[NAME_LENGTH - 1] = '…';
    }
    result
}

impl Panel {
    pub(super) fn new(selection: &Selection, focus: [Option<Focus>; PORT_COUNT]) -> Self {
        let rows = std::array::from_fn(|i| {
            let device = selection.slots.get(i)?;
            Some(Row {
                id: device.id,
                name: short_name(&device.name),
                connected: selection.connected(device.id),
                switches: [Direction::Left, Direction::Right]
                    .map(|d| selection.switch(device.id, d)),
            })
        });
        Self {
            rows,
            add: selection.add(),
            focus,
        }
    }

    pub(super) fn focused(&self) -> bool {
        self.focus.iter().any(Option::is_some)
    }

    pub(super) fn meter(&self, anchor: [usize; 2], id: EndpointId) -> Option<[f32; 2]> {
        let index = self
            .rows
            .iter()
            .position(|row| row.is_some_and(|row| row.id == id && row.connected))?;
        let Layout { x, y } = Layout::new(anchor, index);
        Some([
            (x as f32 + super::LEFT as f32 - 97.) / 1920.,
            (y as f32 + super::TOP as f32) / 1080.,
        ])
    }

    pub(super) fn hit(&self, anchor: [usize; 2], x: f32, y: f32) -> Option<Command> {
        for (index, row) in self.rows.iter().enumerate() {
            let layout = Layout::new(anchor, index);
            let Some(row) = row else {
                return self.add.filter(|_| layout.hit(x, y, 0, 128.));
            };
            if layout.hit(x, y, 106, 22.) {
                return Some(Command::Remove(row.id));
            }
            for (side, offset) in [-145, 145].into_iter().enumerate() {
                if layout.hit(x, y, offset, 17.) {
                    return row.switches[side];
                }
            }
            if layout.hit(x, y, -19, 103.) {
                return row.switches[1];
            }
        }
        None
    }

    pub(super) fn svg(&self, anchor: [usize; 2], labels: &Labels, hover: Option<Target>) -> String {
        let mut out = String::new();
        for (index, row) in self.rows.iter().enumerate() {
            let Layout { x, y } = Layout::new(anchor, index);
            let Some(row) = row else {
                if let Some(add) = self.add {
                    let active = self.focus.contains(&Some(Focus::Add))
                        || hover == Some(Target::Microphone(add));
                    let color = if active { GOLD } else { PAPER };
                    out += &format!(
                        r#"<g transform="translate({x} {y})"><rect x="-127" y="-21" width="254" height="42" rx="21" fill="{INK}" stroke="{color}" stroke-width="3"/><path d="M-110 0h16m-8-8v16" fill="none" stroke="{color}" stroke-width="4" stroke-linecap="round"/></g>"#
                    );
                    out += &text(x + 11, y + 5, 14, color, &labels.pc_add_mic);
                } else if index == 0 {
                    out += &text(x, y + 5, 17, "#cac4c1", &labels.pc_mic_required);
                }
                break;
            };
            let remove = self.focus.contains(&Some(Focus::Remove(row.id)))
                || hover == Some(Target::Microphone(Command::Remove(row.id)));
            let active = self.focus.contains(&Some(Focus::Device(row.id)))
                || row
                    .switches
                    .iter()
                    .flatten()
                    .any(|&c| hover == Some(Target::Microphone(c)));
            let color = if active {
                GOLD
            } else if !row.connected {
                "#ff8875"
            } else {
                PAPER
            };
            let cross = if remove { GOLD } else { PAPER };
            out += &format!(
                r##"<g transform="translate({x} {y})"><rect x="-66" y="-23" width="192" height="46" rx="23" fill="{INK}" stroke="{color}" stroke-width="3"/><circle cx="106" r="14" fill="{cross}"/><path d="M101 -5l10 10m0-10l-10 10" stroke="{INK}" stroke-width="3" stroke-linecap="round"/></g>"##
            );
            let name: String = row.name.iter().collect();
            let label = if row.connected {
                name.trim()
            } else {
                &labels.pc_offline
            };
            let size = match label.chars().count() {
                0..=11 => 16,
                12..=14 => 13,
                _ => 11,
            };
            out += &text(x + 12, y + 5, size, color, label);
            for (side, offset) in [-145, 145].into_iter().enumerate() {
                if let Some(action) = row.switches[side] {
                    let arrow = if hover == Some(Target::Microphone(action)) {
                        PAPER
                    } else {
                        GOLD
                    };
                    crate::display_art::triangle(
                        &mut out,
                        [x as i32 + offset, y as i32],
                        19,
                        side == 1,
                        arrow,
                    );
                }
            }
        }
        out
    }
}
