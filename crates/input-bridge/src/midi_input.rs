//! Each configured endpoint feeds its own controller on fresh pad reads.
//! The driver never takes the input lock or calls the guest.
use crate::{
    desktop::Context,
    keyboard_settings::Column,
    midi_bindings::{Bank, Trigger},
    midi_profiles::{Assignment, Profile, Profiles},
};
mod player;
mod strikes;
use crate::midi_motion::Axis;
mod capture;
use band_lobby::PerformanceRole;
use input_prompts::controls::Button;
use player::Player;
use std::{collections::BTreeMap, sync::Arc, time::Instant};

#[cfg(windows)]
mod ports;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Message {
    Press(Trigger, u8),
    Release(Trigger),
    Axis(Axis, u16),
    Silence,
}

#[cfg(any(windows, test))]
fn decode(bytes: &[u8]) -> Option<(u8, Message)> {
    let &[status, number @ 0..=127, value @ 0..=127] = bytes else {
        return None;
    };
    let message = match status & 0xf0 {
        0xe0 => Message::Axis(Axis::Pitch, u16::from(number) | u16::from(value) << 7),
        0x80 => Message::Release(Trigger::Note(number)),
        0x90 if value == 0 => Message::Release(Trigger::Note(number)),
        0x90 => Message::Press(Trigger::Note(number), value),
        0xb0 if matches!(number, 120 | 123) => Message::Silence,
        0xb0 if number >= 120 => return None,
        0xb0 => Message::Axis(Axis::Cc(number), u16::from(value)),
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
    connected: BTreeMap<Arc<str>, usize>,
    pub listening: Option<(Cell, Instant)>,
    players: BTreeMap<Arc<str>, Player>,
    capture: capture::Capture,
}

impl MidiInput {
    pub fn available(&self, key: &str) -> bool {
        self.connected.contains_key(key)
    }

    pub fn number(&self, key: &str) -> Option<usize> {
        self.connected.get(key).copied()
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
            self.offer_slots(profiles);
            let mut keys: std::collections::BTreeSet<_> = profiles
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
        self.players.clear();
        self.capture = Default::default();
    }

    pub fn disconnect(&mut self, key: &str) {
        self.connected.remove(key);
        self.players.remove(key);
        if self.editor.as_deref() == Some(key) {
            self.listening = None;
            self.capture = Default::default();
        }
    }

    #[cfg(windows)]
    fn offer_slots(&self, profiles: &Profiles) {
        let eligible = self
            .connected
            .keys()
            .filter(|key| {
                profiles.get(key.as_ref()).is_some_and(|p| {
                    p.bindings != Default::default() && p.preferred_role().is_some()
                })
            })
            .cloned()
            .collect();
        crate::gamepads::offer_midi(eligible);
    }

    fn message(
        &mut self,
        profiles: &mut Profiles,
        source: Arc<str>,
        channel: u8,
        event: Message,
        at: Instant,
    ) -> bool {
        if let Some(key) = &self.editor {
            if *key != *source {
                return false;
            }
            let Some((cell @ Cell(bank, row, column), started)) = self.listening else {
                self.capture.observe(channel, event);
                return false;
            };
            if at < started {
                return false;
            }
            let Some(trigger) = self.capture.learn(cell, started, channel, event) else {
                return false;
            };
            self.listening = None;
            return profiles
                .entry(key.clone())
                .or_default()
                .bindings
                .learn(bank, row, column, trigger);
        }
        if let (Some(profile), Some(player)) =
            (profiles.get(source.as_ref()), self.players.get_mut(&source))
        {
            player.apply(profile, channel, event, at);
        }
        false
    }

    #[cfg(test)]
    fn report(&mut self, key: &str) -> player::Report {
        self.report_for(key, Default::default())
    }

    pub(crate) fn report_for(
        &mut self,
        key: &str,
        targets: crate::drum_surface::Targets,
    ) -> player::Report {
        self.players
            .get_mut(key)
            .map(|player| player.report_for(targets))
            .unwrap_or_default()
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
        return profile.menu_button(channel, key, context);
    }
    playing_bank(profile, channel, context, bass)
        .and_then(|bank| profile.bindings.button(bank, key))
        .or_else(|| general.filter(|button| matches!(button, Button::Start | Button::Select)))
}

fn playing_bank(profile: &Profile, channel: u8, context: Context, bass: bool) -> Option<Bank> {
    match (context, profile.route(channel), bass) {
        (Context::PlayingDrums, Assignment::Drums, _) => Some(Bank::Drums),
        (Context::PlayingGuitar, Assignment::Guitar, false)
        | (Context::PlayingGuitar, Assignment::Bass, true) => Some(Bank::Strings),
        _ => None,
    }
}

impl crate::Input {
    pub fn edit_midi(&mut self, key: Option<&str>) {
        self.midi.edit(key, &self.midi_profiles);
    }

    pub fn poll_midi(&mut self) {
        for (port, key) in self.lobby.midi_sources.iter().enumerate() {
            let Some(key) = key else { continue };
            let bass = self
                .lobby
                .player(port)
                .is_some_and(|p| p.role == PerformanceRole::Bass);
            let context = if self.lobby.active().is_some() {
                Context::SelectingRole
            } else {
                Context::for_screen(
                    self.lobby
                        .instrument(port, crate::instrument::Instrument::Guitar),
                    self.menu.playing(),
                )
            };
            self.midi
                .players
                .entry(key.clone())
                .or_default()
                .set_context(context, bass);
        }
        #[cfg(windows)]
        if let Some(ports) = self.midi.ports.take() {
            self.controls_changed |= ports.poll(&mut self.midi, &mut self.midi_profiles);
            self.midi.ports = Some(ports);
        }
    }
}

#[cfg(all(windows, feature = "song-benchmark"))]
pub(crate) fn trial_hit(
    surface: crate::drum_surface::DrumSurface,
    targets: crate::drum_surface::Targets,
) -> u16 {
    let mut player = Player::default();
    player.set_context(Context::PlayingDrums, false);
    let mut profile = Profile {
        all: Assignment::Drums,
        ..Default::default()
    };
    let Some(row) = crate::drum_surface::DrumSurface::ALL
        .iter()
        .position(|item| *item == surface)
    else {
        return 0;
    };
    profile
        .bindings
        .learn(Bank::Drums, row, Column::Primary, Trigger::Note(42));
    player.apply(
        &profile,
        9,
        Message::Press(Trigger::Note(42), 96),
        Instant::now(),
    );
    player.report_for(targets).buttons
}

#[cfg(test)]
mod tests;
