//! Place controls in local panel space, measured in the authored row pitch.
use super::{Item, Navigation, navigation::Tab};
use crate::{Input, binding_grid::VISIBLE, keyboard_settings::InstrumentKeys};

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
    let mut slot = 0;
    let mut previous = None;
    let mut index = 0;
    // Leave the floral footer clear even when both group headings are visible.
    let step = if nav.first == 0 { 1. } else { 0.875 };
    let mut y = -0.12;
    for (item, text) in rows {
        let focused = nav.selected == Some(item);
        let role = Role::Button(item);
        match item {
            Item::Controls => page.push(Label::new(role, text, 0., 5., focused)),
            Item::Tab(tab) => {
                let x = super::tabs::center(tab);
                page.push(Label::new(role, text, x, -2.26, focused || tab == nav.tab));
            }
            Item::MoreMidi => page.push(Label::new(role, text, 0., 7.88, focused)),
            Item::Icons(_) => {
                page.push(Label::new(role, text, 0., slot as f32, focused));
                slot += 1;
            }
            Item::Restore => {
                if !desktop && slot == 0 {
                    page.push(Label::new(
                        Role::Caption,
                        labels.pc_disconnected.to_string(),
                        0.,
                        0.,
                        false,
                    ));
                }
                let caption = if input.keyboard.listening.is_some() {
                    labels.pc_press_key.to_string()
                } else {
                    text
                };
                let role = if input.keyboard.listening.is_some() {
                    Role::Caption
                } else {
                    role
                };
                page.push(Label::new(
                    role,
                    caption,
                    0.,
                    if desktop { 7.88 } else { 4. },
                    focused,
                ));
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
                        y - if index == nav.first + 1 { 1. } else { step },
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
            labels.pc_prompts.to_string(),
            0.,
            -1.,
            true,
        ));
    }
    if nav.in_settings() && nav.tab == Tab::Midi {
        page.push(Label::new(
            Role::Caption,
            labels.pc_midi_inputs.to_string(),
            0.,
            -1.,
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
                i as f32 - 0.12,
                false,
            ));
        }
    }
    if desktop && nav.in_settings() {
        page.push(Label::new(
            Role::Column(0),
            labels.pc_primary.to_string(),
            1.35,
            -1.12,
            false,
        ));
        page.push(Label::new(
            Role::Column(1),
            labels.pc_alternate.to_string(),
            8.8,
            -1.12,
            false,
        ));
    }
    page
}
