//! Place controls in local panel space, measured in the authored row pitch.
use super::{
    Item, Navigation,
    navigation::{MidiControl, Tab},
};
use crate::{Input, binding_grid::VISIBLE, instrument_bindings::InstrumentKeys};

// Reserve space above the flower for the action and its capture prompt.
// All measurements are relative to the original panel's button pitch.
const HEADING_ROW: f32 = -2.18;
const FIRST_ACTION_ROW: f32 = -1.04;
const FOOTER_ROW: f32 = 7.0;
const LAST_ACTION_ROW: f32 = FOOTER_ROW - 1.30;

fn action_pitch(rows: &[(Item, String)], first: usize, first_row: f32) -> f32 {
    // The first group uses the heading row. Each subsequent group's
    // first action also needs a section heading inside the scroll window.
    let breaks = rows
        .iter()
        .filter(|(item, _)| matches!(item, Item::Key(..)))
        .skip(first)
        .take(VISIBLE)
        .skip(1)
        .filter(|(item, _)| matches!(item, Item::Key(_, 0)))
        .count();
    (LAST_ACTION_ROW - first_row) / (VISIBLE - 1 + breaks) as f32
}

pub(super) enum Role {
    Button(Item),
    Column(usize),
    Capture,
    Heading,
    Countdown(u8),
    Caption,
}

pub(super) struct Label {
    pub role: Role,
    pub text: String,
    pub x: f32,
    pub row: f32,
    pub focused: bool,
}

impl Label {
    pub fn new(role: Role, text: String, x: f32, row: f32, focused: bool) -> Self {
        Self {
            role,
            text,
            x,
            row,
            focused,
        }
    }
}

pub(super) fn compose(input: &Input, nav: &Navigation, rows: Vec<(Item, String)>) -> Vec<Label> {
    let labels = &input.labels;
    let mut page = Vec::new();
    if nav.in_audio() {
        return super::audio_page::compose(input, nav, rows);
    }
    if nav.in_display() {
        return super::display_page::compose(input, nav, rows);
    }
    let desktop = nav.tab == Tab::Desktop;
    let pad_count = rows
        .iter()
        .filter(|(item, _)| matches!(item, Item::Gamepad(_)))
        .count();
    let mut slot = 0;
    let mut previous = None;
    let mut index = 0;
    let heading = if pad_count > 1 { -1.14 } else { HEADING_ROW };
    let mut y = if pad_count > 1 {
        -0.12
    } else {
        FIRST_ACTION_ROW
    };
    let step = action_pitch(&rows, nav.first, y);
    for (item, text) in rows {
        let focused = nav.selected == Some(item);
        let role = Role::Button(item);
        match item {
            Item::Controls => page.push(Label::new(role, text, 0., 5., focused)),
            Item::Display => page.push(Label::new(role, text, 0., 6., focused)),
            Item::Audio => page.push(Label::new(
                role,
                text,
                0.,
                if input.display.available { 7. } else { 6. },
                focused,
            )),
            Item::Device(_) | Item::Output(_) | Item::OutputTab(_) | Item::Decision(_) => continue,
            Item::Tab(tab) => {
                let x = super::tabs::center(tab);
                page.push(Label::new(role, text, x, -3.85, focused || tab == nav.tab));
            }
            Item::Midi(control) => {
                let (x, row) = match control {
                    MidiControl::Input(i) => (0., FIRST_ACTION_ROW + (i - nav.first) as f32 * step),
                    MidiControl::Mode => (0., FIRST_ACTION_ROW),
                    MidiControl::Instrument(None) => (0., 0.6),
                    MidiControl::Instrument(Some(index)) => {
                        let half = crate::midi_profiles::CHANNEL_COUNT / 2;
                        let pitch = LAST_ACTION_ROW / (half - 1) as f32;
                        let x = if index < half { -7. } else { 7. };
                        (x, (index % half) as f32 * pitch)
                    }
                    MidiControl::More | MidiControl::Reset => (0., FOOTER_ROW),
                };
                page.push(Label::new(role, text, x, row, focused));
            }
            Item::Gamepad(port) => {
                page.push(Label::new(
                    role,
                    text,
                    super::tabs::pad_center(slot, pad_count),
                    -2.44,
                    focused || nav.editing_port() == Some(port),
                ));
                slot += 1;
            }
            Item::Restore => {
                if input.capturing() {
                    // Reserve half the glyph run on either side of the centered label.
                    let (prompt, offset) = if input.pad_capture.is_some() {
                        (&labels.pc_pad_capture, -1.2)
                    } else {
                        (&labels.pc_press_key, -0.65)
                    };
                    let caption = format!("{prompt}   -   {}", labels.pc_cancel_capture);
                    page.push(Label::new(
                        Role::Capture,
                        caption,
                        offset,
                        FOOTER_ROW,
                        false,
                    ));
                } else {
                    page.push(Label::new(role, text, 0., FOOTER_ROW, focused));
                }
            }
            Item::Key(group, _) => {
                let visible = (nav.first..nav.first + VISIBLE).contains(&index);
                index += 1;
                if !visible {
                    continue;
                }
                if previous != Some(group) {
                    let title = match group {
                        InstrumentKeys::Strings => &labels.pc_strings,
                        InstrumentKeys::Drums => &labels.drum,
                    };
                    if previous.is_some() {
                        y += step;
                    }
                    page.push(Label::new(
                        Role::Caption,
                        title.to_string(),
                        -7.5,
                        if previous.is_none() {
                            heading
                        } else {
                            y - step
                        },
                        true,
                    ));
                    previous = Some(group);
                }
                page.push(Label::new(role, text, -7.5, y, focused));
                y += step;
            }
        }
    }
    if nav.in_settings() && nav.tab == Tab::Gamepad {
        if let Some(port) = nav.editing_port() {
            let title = if pad_count > 1 {
                labels.pc_pad_bindings.to_string()
            } else {
                format!(
                    "{} {port}   -   {}",
                    labels.pc_gamepad,
                    Navigation::family_name(input, port)
                )
            };
            page.push(Label::new(Role::Column(0), title, 5., heading, false));
        } else {
            page.push(Label::new(
                Role::Caption,
                labels.pc_disconnected.to_string(),
                0.,
                0.,
                false,
            ));
        }
    }
    if nav.in_settings() && nav.tab == Tab::Midi {
        page.push(Label::new(
            Role::Caption,
            nav.midi_endpoint().map_or_else(
                || labels.pc_midi_inputs.to_string(),
                |port| port.name.clone(),
            ),
            0.,
            HEADING_ROW,
            true,
        ));
        if nav.midi.inputs.is_empty() {
            page.push(Label::new(
                Role::Caption,
                labels.pc_no_midi.to_string(),
                0.,
                0.5,
                false,
            ));
        }
    }
    if desktop && nav.in_settings() {
        page.push(Label::new(
            Role::Column(0),
            labels.pc_primary.to_string(),
            1.35,
            HEADING_ROW,
            false,
        ));
        page.push(Label::new(
            Role::Column(1),
            labels.pc_alternate.to_string(),
            8.8,
            HEADING_ROW,
            false,
        ));
    }
    page
}

#[cfg(test)]
mod tests {
    use super::*;
    use band_lobby::DeviceKind;

    fn assert_footer_clearance(input: &Input, nav: &Navigation) {
        let page = compose(input, nav, nav.rows(input));
        let restore = page
            .iter()
            .find(|label| matches!(label.role, Role::Button(Item::Restore)))
            .unwrap();
        assert!(restore.row <= 7.0);
        for label in &page {
            if matches!(label.role, Role::Button(Item::Key(..) | Item::Gamepad(_))) {
                assert!(restore.row - label.row >= 1.25);
            }
        }
    }

    #[test]
    fn restore_stays_clear_of_the_flower_and_the_last_action() {
        let mut input = Input::default();
        let mut nav = Navigation::default();
        nav.focus(&mut input, Some(Item::Controls));
        nav.activate(&mut input);
        let actions = nav
            .rows(&input)
            .iter()
            .filter(|(item, _)| matches!(item, Item::Key(..)))
            .count();
        for first in 0..=actions - VISIBLE {
            nav.first = first;
            assert_footer_clearance(&input, &nav);
        }
        nav.focus(&mut input, Some(Item::Tab(Tab::Gamepad)));
        nav.activate(&mut input);
        for port in 1..crate::local_lobby::PORT_COUNT {
            input.lobby.connection(port, Some(DeviceKind::Gamepad));
            input.lobby.profiles.connect(port, port as u32, "test");
            nav.validate_device(&mut input);
            assert_footer_clearance(&input, &nav);
        }
        nav.focus(&mut input, Some(Item::Gamepad(1)));
        nav.activate(&mut input);
        assert_eq!(nav.editing_port(), Some(1));
        for first in 0..=actions - VISIBLE {
            nav.first = first;
            assert_footer_clearance(&input, &nav);
        }
    }
}
