//! Bind the editor to an endpoint key even when Windows renumbers the ports.
use super::{Input, Item, Navigation, Tab, VISIBLE};
use crate::midi_bindings::Bank;
use crate::{midi_inputs::Endpoint, midi_profiles::Assignment, ui_locale::Labels};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MidiControl {
    Input(usize),
    More,
    Mode,
    Instrument(Option<usize>),
    Assign,
    Binding(Bank, usize),
    Routing,
    Reset,
}

fn caption(labels: &Labels, instrument: Assignment) -> &str {
    match instrument {
        Assignment::Off => &labels.pc_midi_off,
        Assignment::Guitar => &labels.guitar,
        Assignment::Bass => &labels.bass,
        Assignment::Drums => &labels.drum,
    }
}

impl Item {
    pub fn binding(self) -> bool {
        matches!(self, Self::Key(..) | Self::Midi(MidiControl::Binding(..)))
    }

    pub fn starts_group(self) -> bool {
        matches!(
            self,
            Self::Key(_, 0) | Self::Midi(MidiControl::Binding(_, 0))
        )
    }
}

impl Navigation {
    pub fn sync_midi_editor(&mut self, input: &mut Input) {
        let editing =
            self.tab == Tab::Midi && self.in_settings() && !self.in_audio() && !self.in_display();
        if editing && self.midi.inputs.len() == 1 && self.edited_midi.is_none() {
            self.edited_midi = Some(self.midi.inputs[0].key.clone());
        }
        let owner = self
            .midi_endpoint()
            .filter(|_| editing)
            .map(|port| port.key.as_str());
        input.edit_midi(owner);
    }

    pub(super) fn leave_bindings(&mut self, input: &mut Input) {
        self.midi_bindings = false;
        self.first = 0;
        input.binding_scroll = Default::default();
        self.focus(input, Some(Item::Midi(MidiControl::Assign)));
        input.menu.cancel();
    }
    pub fn midi_endpoint(&self) -> Option<&Endpoint> {
        let key = self.edited_midi.as_ref()?;
        self.midi
            .inputs
            .iter()
            .find(|endpoint| endpoint.key == *key)
    }

    pub fn reconcile_midi(&mut self, input: &mut Input) {
        input.menu.cancel();
        if self.midi_endpoint().is_none() {
            input.edit_midi(None);
            self.open(Tab::Midi);
        }
    }

    pub(super) fn leave_midi_editor(&mut self) {
        let index = self
            .midi
            .inputs
            .iter()
            .position(|port| Some(&port.key) == self.edited_midi.as_ref());
        self.open(Tab::Midi);
        if let Some(index) = index {
            self.first = index / VISIBLE * VISIBLE;
            self.selected = Some(Item::Midi(MidiControl::Input(index)));
        }
    }

    pub(super) fn change_midi(&mut self, input: &mut Input, control: MidiControl, forward: bool) {
        if self.tab != Tab::Midi {
            return;
        }
        let Some(endpoint) = self.midi_endpoint() else {
            match control {
                MidiControl::Input(index) => {
                    if let Some(endpoint) = self.midi.inputs.get(index) {
                        self.edited_midi = Some(endpoint.key.clone());
                        self.selected = Some(Item::Midi(MidiControl::Mode));
                    }
                }
                MidiControl::More => {
                    self.first += VISIBLE;
                    if self.first >= self.midi.inputs.len() {
                        self.first = 0;
                    }
                    input.menu.cancel();
                }
                _ => {}
            }
            return;
        };
        let key = &endpoint.key;
        if self.midi_bindings {
            match control {
                MidiControl::Routing => self.leave_bindings(input),
                MidiControl::Binding(bank, row)
                    if bank.button(row).is_some() && input.midi.available(key) =>
                {
                    input.midi.listening = Some((
                        crate::midi_input::Cell(bank, row, self.column),
                        std::time::Instant::now(),
                    ));
                    input.menu.cancel();
                }
                _ => {}
            }
            return;
        }
        if control == MidiControl::Assign {
            self.midi_bindings = true;
            self.first = 0;
            self.column = crate::keyboard_settings::Column::Primary;
            self.focus(
                input,
                Some(Item::Midi(MidiControl::Binding(Bank::General, 0))),
            );
            input.menu.cancel();
            return;
        }
        let mut profile = input.midi_profiles.get(key).copied().unwrap_or_default();
        match control {
            MidiControl::Mode => profile.per_channel = !profile.per_channel,
            MidiControl::Instrument(channel) => {
                if !profile.change(channel, forward) {
                    return;
                }
            }
            MidiControl::Reset => profile = Default::default(),
            _ => return,
        }
        if profile == Default::default() {
            input.midi_profiles.remove(key);
        } else {
            input.midi_profiles.insert(key.clone(), profile);
        }
        input.controls_changed = true;
    }

    pub(super) fn midi_rows(&self, input: &Input, rows: &mut Vec<(Item, String)>) {
        let labels = &input.labels;
        let mut push = |item, text| rows.push((Item::Midi(item), text));
        let Some(endpoint) = self.midi_endpoint() else {
            for (index, endpoint) in self
                .midi
                .inputs
                .iter()
                .enumerate()
                .skip(self.first)
                .take(VISIBLE)
            {
                push(MidiControl::Input(index), endpoint.name.clone());
            }
            if self.midi.inputs.len() > VISIBLE {
                push(MidiControl::More, labels.pc_more.to_string());
            }
            return;
        };
        if self.midi_bindings {
            for bank in Bank::ALL {
                for (row, caption) in bank.captions(labels).into_iter().enumerate() {
                    push(MidiControl::Binding(bank, row), caption.to_owned());
                }
            }
            push(MidiControl::Routing, labels.pc_midi_routing.to_string());
            return;
        }
        let profile = input
            .midi_profiles
            .get(&endpoint.key)
            .copied()
            .unwrap_or_default();
        let mode = if profile.per_channel {
            &labels.pc_midi_split
        } else {
            &labels.pc_midi_all
        };
        push(MidiControl::Mode, mode.to_string());
        if profile.per_channel {
            for (index, instrument) in profile.channels.into_iter().enumerate() {
                push(
                    MidiControl::Instrument(Some(index)),
                    caption(labels, instrument).to_owned(),
                );
            }
        } else {
            push(
                MidiControl::Instrument(None),
                caption(labels, profile.all).to_owned(),
            );
        }
        push(MidiControl::Assign, labels.pc_midi_assign.to_string());
        push(MidiControl::Reset, labels.pc_midi_reset.to_string());
    }
}
