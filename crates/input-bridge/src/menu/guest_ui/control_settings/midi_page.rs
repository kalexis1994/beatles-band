//! Routing and performance bindings share the native Options panel and tabs.
use super::{
    Item, Navigation,
    navigation::MidiControl,
    page::{Label, Role, action_pitch},
};
use crate::{
    Input,
    binding_grid::VISIBLE,
    midi_profiles::{Assignment, CHANNEL_COUNT},
};

pub(super) fn compose(input: &Input, nav: &Navigation, rows: Vec<(Item, String)>) -> Vec<Label> {
    let labels = &input.labels;
    let mut page = Vec::new();
    for (item, text) in &rows {
        if let Item::Tab(tab) = *item {
            page.push(Label::new(
                Role::Button(*item),
                text.clone(),
                super::tabs::center(tab),
                -3.85,
                nav.selected == Some(*item) || tab == nav.tab,
            ));
        }
    }
    let endpoint = nav.midi_endpoint();
    let title = endpoint.map_or_else(
        || labels.pc_midi_inputs.to_string(),
        |port| port.name.clone(),
    );
    page.push(Label::new(Role::SectionTitle, title, 0., -2.25, true));
    if nav.midi.inputs.is_empty() {
        page.push(Label::new(
            Role::Caption,
            labels.pc_no_midi.to_string(),
            0.,
            0.8,
            false,
        ));
        page.push(Label::new(
            Role::Caption,
            labels.pc_midi_connect.to_string(),
            0.,
            2.35,
            false,
        ));
    }
    if nav.midi_bindings {
        bindings(&mut page, input, nav, rows);
        return page;
    }
    let split = rows
        .iter()
        .any(|(item, _)| matches!(item, Item::Midi(MidiControl::Instrument(Some(_)))));
    for (item, text) in rows {
        let Item::Midi(control) = item else {
            continue;
        };
        let (x, y) = match control {
            MidiControl::Input(index) => (0., -0.95 + (index - nav.first) as f32 * 0.94),
            MidiControl::Mode => (5., if split { -1.14 } else { -0.48 }),
            MidiControl::Instrument(None) => (5., 1.05),
            MidiControl::Instrument(Some(index)) => {
                let half = CHANNEL_COUNT / 2;
                (
                    if index < half { -4.55 } else { 9.85 },
                    0.04 + (index % half) as f32 * 0.82,
                )
            }
            MidiControl::Assign if split => (-7.2, 7.),
            MidiControl::Assign => (0., 4.78),
            MidiControl::Reset if split => (7.2, 7.),
            MidiControl::More | MidiControl::Reset => (0., 7.),
            MidiControl::Binding(..) | MidiControl::Routing => continue,
        };
        let heading = match control {
            MidiControl::Mode => Some((-7., labels.pc_midi_mode.to_string())),
            MidiControl::Instrument(None) => Some((-7., labels.pc_midi_instrument.to_string())),
            MidiControl::Instrument(Some(channel)) => Some((
                x - 7.18,
                format!("{} {:02}", labels.pc_midi_channel, channel + 1),
            )),
            _ => None,
        };
        if let Some((left, caption)) = heading {
            page.push(Label::new(
                Role::MidiCaption(item),
                caption,
                left,
                y,
                nav.selected == Some(item),
            ));
        }
        page.push(Label::new(
            Role::Button(item),
            text,
            x,
            y,
            nav.selected == Some(item),
        ));
    }
    if let Some(port) = endpoint
        && !split
    {
        let hint = if !input.midi.available(&port.key) {
            &labels.pc_midi_busy
        } else if input
            .midi_profiles
            .get(&port.key)
            .is_none_or(|p| p.all == Assignment::Off)
        {
            &labels.pc_midi_choose
        } else {
            &labels.pc_midi_shared
        };
        page.push(Label::new(Role::Caption, hint.to_string(), 0., 2.65, false));
    }
    page
}

fn bindings(page: &mut Vec<Label>, input: &Input, nav: &Navigation, rows: Vec<(Item, String)>) {
    let labels = &input.labels;
    let heading = -1.10;
    let mut y = 0.;
    let step = action_pitch(&rows, nav.first, y);
    let mut active = None;
    let mut index = 0;
    for (item, text) in rows {
        let Item::Midi(MidiControl::Binding(bank, _)) = item else {
            continue;
        };
        let visible = (nav.first..nav.first + VISIBLE).contains(&index);
        index += 1;
        if !visible {
            continue;
        }
        if active != Some(bank) {
            let row = if active.is_none() {
                heading
            } else {
                y += step;
                y - step
            };
            page.push(Label::new(
                Role::Caption,
                bank.title(labels).to_owned(),
                -7.5,
                row,
                true,
            ));
            active = Some(bank);
        }
        page.push(Label::new(
            Role::Button(item),
            text,
            -7.5,
            y,
            nav.selected == Some(item),
        ));
        y += step;
    }
    for (column, (caption, x)) in [(&labels.pc_primary, 1.35), (&labels.pc_alternate, 8.8)]
        .into_iter()
        .enumerate()
    {
        page.push(Label::new(
            Role::Column(column),
            caption.to_string(),
            x,
            heading,
            false,
        ));
    }
    let back = Item::Midi(MidiControl::Routing);
    if input.midi.listening.is_some() {
        let hint = format!("{}   -   {}", labels.pc_midi_play, labels.pc_cancel_capture);
        page.push(Label::new(Role::Capture, hint, -0.82, 7., false));
    } else {
        let caption = if nav
            .midi_endpoint()
            .is_some_and(|port| input.midi.available(&port.key))
        {
            &labels.pc_midi_routing
        } else {
            &labels.pc_midi_busy
        };
        page.push(Label::new(
            Role::Button(back),
            caption.to_string(),
            0.,
            7.,
            nav.selected == Some(back),
        ));
    }
}
