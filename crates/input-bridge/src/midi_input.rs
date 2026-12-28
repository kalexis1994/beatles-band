//! Short MIDI messages become pad reports on the same fresh reads as the desktop.
//! The driver never takes the input lock or calls the guest.
use crate::{
    desktop::Context,
    keyboard_settings::Column,
    midi_bindings::{Bank, Trigger},
    midi_profiles::{Assignment, Profile, Profiles},
};
use band_lobby::PerformanceRole;
use input_prompts::controls::Button;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
    time::Instant,
};

#[cfg(windows)]
mod ports;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Message {
    Press(Trigger),
    Release(Trigger),
    Silence,
}

#[cfg(any(windows, test))]
fn decode(bytes: &[u8]) -> Option<(u8, Message)> {
    let &[status, number @ 0..=127, value @ 0..=127] = bytes else {
        return None;
    };
    let message = match status & 0xf0 {
        0x80 => Message::Release(Trigger::Note(number)),
        0x90 if value == 0 => Message::Release(Trigger::Note(number)),
        0x90 => Message::Press(Trigger::Note(number)),
        0xb0 if matches!(number, 120 | 123) => Message::Silence,
        0xb0 if number >= 120 => return None,
        0xb0 if value >= 64 => Message::Press(Trigger::Control(number)),
        0xb0 => Message::Release(Trigger::Control(number)),
        _ => return None,
    };
    Some((status & 15, message))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell(pub Bank, pub usize, pub Column);

#[derive(Default)]
pub struct MidiInput {
    #[cfg(windows)]
    ports: Option<ports::Ports>,
    editor: Option<String>,
    connected: BTreeSet<Arc<str>>,
    pub listening: Option<(Cell, Instant)>,
    held: BTreeMap<(Arc<str>, u8, Trigger), u16>,
    pending: u16,
    context: Option<(Context, bool)>,
}

impl MidiInput {
    pub fn available(&self, key: &str) -> bool {
        self.connected.contains(key)
    }

    pub fn edit(&mut self, key: Option<&str>, profiles: &Profiles) {
        if self.editor.as_deref() != key {
            self.clear();
            self.editor = key.map(str::to_owned);
            self.refresh(profiles);
        }
    }

    pub fn refresh(&mut self, profiles: &Profiles) {
        #[cfg(windows)]
        {
            let mut keys: BTreeSet<_> = profiles
                .iter()
                .filter(|(_, profile)| profile.bindings != Default::default())
                .map(|(key, _)| key.clone())
                .collect();
            keys.extend(self.editor.iter().cloned());
            if self.ports.is_none() && !keys.is_empty() {
                self.ports = ports::Ports::start();
            }
            if let Some(ports) = &self.ports {
                ports.watch(keys);
            }
        }
        #[cfg(not(windows))]
        let _ = profiles;
    }

    pub fn clear(&mut self) {
        self.listening = None;
        self.held.clear();
        self.pending = 0;
    }

    pub fn disconnect(&mut self, key: &str) {
        self.connected.remove(key);
        self.held.retain(|(port, _, _), _| port.as_ref() != key);
        if self.editor.as_deref() == Some(key) {
            self.listening = None;
        }
    }

    fn message(
        &mut self,
        profiles: &mut Profiles,
        source: Arc<str>,
        channel: u8,
        event: Message,
        at: Instant,
    ) -> bool {
        let trigger = match event {
            Message::Silence => {
                self.held
                    .retain(|(key, ch, _), _| *key != source || *ch != channel);
                return false;
            }
            Message::Release(key) => {
                self.held.remove(&(source, channel, key));
                return false;
            }
            Message::Press(key) => key,
        };
        if let Some(key) = &self.editor {
            if *key != *source {
                return false;
            }
            let Some((Cell(bank, row, column), started)) = self.listening else {
                return false;
            };
            if at < started {
                return false;
            }
            self.listening = None;
            return profiles
                .entry(key.clone())
                .or_default()
                .bindings
                .learn(bank, row, column, trigger);
        }
        let Some(profile) = profiles.get(source.as_ref()) else {
            return false;
        };
        let Some((context, bass)) = self.context else {
            return false;
        };
        if let Some(button) = mapped_button(profile, channel, trigger, context, bass) {
            let button = button as u16;
            if self
                .held
                .insert((source, channel, trigger), button)
                .is_none()
            {
                self.pending |= button;
            }
        }
        false
    }

    fn report(&mut self) -> u16 {
        self.held
            .values()
            .fold(std::mem::take(&mut self.pending), |bits, held| bits | held)
    }
}

fn mapped_button(
    profile: &Profile,
    channel: u8,
    key: Trigger,
    context: Context,
    bass: bool,
) -> Option<Button> {
    let general = profile.bindings.button(Bank::General, key);
    if matches!(context, Context::Menu | Context::SelectingRole) {
        return general;
    }
    let route = if profile.per_channel {
        *profile.channels.get(channel as usize)?
    } else {
        profile.all
    };
    let bank = match (context, route, bass) {
        (Context::PlayingDrums, Assignment::Drums, _) => Some(Bank::Drums),
        (Context::PlayingGuitar, Assignment::Guitar, false)
        | (Context::PlayingGuitar, Assignment::Bass, true) => Some(Bank::Strings),
        _ => None,
    };
    bank.and_then(|bank| profile.bindings.button(bank, key))
        .or_else(|| general.filter(|button| matches!(button, Button::Start | Button::Select)))
}

impl crate::Input {
    pub fn edit_midi(&mut self, key: Option<&str>) {
        self.midi.edit(key, &self.midi_profiles);
    }

    pub fn midi_buttons(&mut self) -> u16 {
        let bass = self
            .lobby
            .player(0)
            .is_some_and(|player| player.role == PerformanceRole::Bass);
        let context = (self.context, bass);
        if self.midi.context != Some(context) {
            self.midi.clear();
            self.midi.context = Some(context);
        }
        #[cfg(windows)]
        if let Some(ports) = self.midi.ports.take() {
            self.controls_changed |= ports.poll(&mut self.midi, &mut self.midi_profiles);
            self.midi.ports = Some(ports);
        }
        self.midi.report()
    }
}

#[cfg(test)]
mod tests;
