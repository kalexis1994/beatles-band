//! Place controls in local panel space, measured in the authored row pitch.
use super::{Item, Navigation, navigation::Tab};
use crate::{Input, binding_grid::VISIBLE, instrument_bindings::InstrumentKeys};

// Reserve space above the flower for the action and its capture prompt.
// All measurements are relative to the original panel's button pitch.
const HEADING_ROW: f32 = -2.18;
const FIRST_ACTION_ROW: f32 = -1.04;
const FOOTER_ROW: f32 = 7.0;
const LAST_ACTION_ROW: f32 = FOOTER_ROW - 1.30;

fn action_pitch(rows: &[(Item, String)], first: usize) -> f32 {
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
    (LAST_ACTION_ROW - FIRST_ACTION_ROW) / (VISIBLE - 1 + breaks) as f32
}

pub(super) enum Role {
    Button(Item),
    Column(usize),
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
    let desktop = nav.tab == Tab::Desktop;
    let editing = nav.has_bindings();
    let pad_count = rows
        .iter()
        .filter(|(item, _)| matches!(item, Item::Gamepad(_)))
        .count();
    let mut slot = 0;
    let mut previous = None;
    let mut index = 0;
    let step = action_pitch(&rows, nav.first);
    let mut y = FIRST_ACTION_ROW;
    for (item, text) in rows {
        let focused = nav.selected == Some(item);
        let role = Role::Button(item);
        match item {
            Item::Controls => page.push(Label::new(role, text, 0., 5., focused)),
            Item::Tab(tab) => {
                let x = super::tabs::center(tab);
                page.push(Label::new(role, text, x, -3.85, focused || tab == nav.tab));
            }
            Item::MoreMidi => page.push(Label::new(role, text, 0., FOOTER_ROW, focused)),
            Item::Gamepad(_) => {
                page.push(Label::new(
                    role,
                    text,
                    0.,
                    FIRST_ACTION_ROW + slot as f32,
                    focused,
                ));
                slot += 1;
            }
            Item::Icons(_) => {
                page.push(Label::new(
                    role,
                    text,
                    0.,
                    FIRST_ACTION_ROW + slot as f32 + 1.7,
                    focused,
                ));
                slot += 1;
            }
            Item::Restore => {
                if !editing && slot == 0 {
                    page.push(Label::new(
                        Role::Caption,
                        labels.pc_disconnected.to_string(),
                        0.,
                        0.,
                        false,
                    ));
                }
                let caption = if input.pad_capture.is_some() {
                    labels.pc_pad_capture.to_string()
                } else if input.keyboard.listening.is_some() {
                    labels.pc_press_key.to_string()
                } else {
                    text
                };
                let role = if input.capturing() {
                    Role::Caption
                } else {
                    role
                };
                page.push(Label::new(role, caption, 0., FOOTER_ROW, focused));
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
                            HEADING_ROW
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
    if nav.in_settings() && nav.tab == Tab::Gamepad && slot > 0 {
        page.push(Label::new(
            Role::Caption,
            labels.pc_pad_bindings.to_string(),
            0.,
            HEADING_ROW,
            true,
        ));
    }
    if pad_count > 0 {
        page.push(Label::new(
            Role::Caption,
            labels.pc_prompts.to_string(),
            0.,
            FIRST_ACTION_ROW + pad_count as f32 + 0.45,
            true,
        ));
    }
    if let Some(port) = nav.editing_port() {
        let family = match input.lobby.profiles.detected(port) {
            crate::controller_profiles::Family::Xbox => "XBOX",
            crate::controller_profiles::Family::DualSense => "PLAYSTATION",
        };
        page.push(Label::new(
            Role::Column(0),
            format!("{} {port}   -   {family}", labels.pc_gamepad),
            5.,
            HEADING_ROW,
            false,
        ));
    }
    if nav.in_settings() && nav.tab == Tab::Midi {
        page.push(Label::new(
            Role::Caption,
            labels.pc_midi_inputs.to_string(),
            0.,
            HEADING_ROW,
            true,
        ));
        if nav.midi.names.is_empty() {
            page.push(Label::new(
                Role::Caption,
                labels.pc_no_midi.to_string(),
                0.,
                0.5,
                false,
            ));
        }
        for (i, name) in nav
            .midi
            .names
            .iter()
            .skip(nav.first)
            .take(VISIBLE)
            .enumerate()
        {
            page.push(Label::new(
                Role::Caption,
                name.clone(),
                0.,
                FIRST_ACTION_ROW + i as f32 * step,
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
            if matches!(
                label.role,
                Role::Button(Item::Key(..) | Item::Icons(_) | Item::Gamepad(_))
            ) {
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
