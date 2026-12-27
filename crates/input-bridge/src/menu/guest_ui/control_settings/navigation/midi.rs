//! Bind the editor to an endpoint key even when Windows renumbers the ports.
use super::{Input, Item, Navigation, Tab, VISIBLE};
use crate::{midi_inputs::Endpoint, midi_profiles::Assignment, ui_locale::Labels};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MidiControl {
    Input(usize),
    More,
    Mode,
    Instrument(Option<usize>),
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

impl Navigation {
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
        push(
            MidiControl::Mode,
            format!("{}   -   {mode}", labels.pc_midi_mode),
        );
        if profile.per_channel {
            for (index, instrument) in profile.channels.into_iter().enumerate() {
                push(
                    MidiControl::Instrument(Some(index)),
                    format!(
                        "{} {:02}   -   {}",
                        labels.pc_midi_channel,
                        index + 1,
                        caption(labels, instrument)
                    ),
                );
            }
        } else {
            push(
                MidiControl::Instrument(None),
                format!(
                    "{}   -   {}",
                    labels.pc_midi_instrument,
                    caption(labels, profile.all)
                ),
            );
        }
        push(MidiControl::Reset, labels.pc_midi_reset.to_string());
    }
}
