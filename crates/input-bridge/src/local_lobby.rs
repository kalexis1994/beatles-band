//! Host choices live across songs in a local Quickplay session. Native
//! membership remains authoritative for admission to the next screen.
mod controls;
pub(crate) mod microphones;
pub(crate) use controls::RoleFeedback;
mod parts;
pub(crate) mod selector;
use band_lobby::{BandLobby, ControlDevice, DeviceId, DeviceKind, LobbyError, PerformanceRole};
pub(crate) use parts::PartMenu;
pub(crate) use selector::fade;
use std::sync::LazyLock;

#[cfg(test)]
mod tests;

pub(crate) const PORT_COUNT: usize = 4;
pub(crate) type Seats = [Option<Member>; 4];
pub(crate) type SeatProfiles = [Option<Family>; PORT_COUNT];

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Member {
    pub id: [u8; 16],
    pub port: usize,
    pub family: Family,
    pub track: Option<PerformanceRole>,
    pub ready_to_load: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Family {
    Strings,
    Drums,
    Vocals,
    Unassigned,
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Observation {
    #[default]
    Unavailable,
    Transition,
    Intro,
    Title([u8; 4]),
    Outside,
    MainMenu,
    LocalMenu,
    Lobby(Seats),
    Songs,
    Parts(Seats, [Option<PartMenu>; PORT_COUNT]),
}

#[derive(Default)]
pub(crate) struct LocalLobby {
    pub(crate) profiles: crate::controller_profiles::Profiles,
    pub(crate) style_prompts: selector::StylePrompts,
    midi_hints: [Option<selector::MidiHints>; PORT_COUNT],
    pub(crate) midi_sources: [Option<std::sync::Arc<str>>; PORT_COUNT],
    model: BandLobby,
    pub(crate) microphones: microphones::Selection,
    last: Observation,
    connections_changed: bool,
    pub(crate) local: bool,
    pub(crate) anchors: Option<[[f32; 2]; 4]>,
    /// Controller families last applied to the native seat offers, by port.
    pub(crate) seat_profiles: Option<SeatProfiles>,
    busy: bool,
    transitioning: bool,
    controls: controls::SelectionControls,
    parts: parts::PartAssignments,
    // Loading, gameplay and pause do not expose the matchmaking screen.
    // Keep the confirmed profile until the session returns to a menu.
    playing_drums: Option<usize>,
}

// The host keeps each connected controller on a stable port.
// Reserve a separate identity for the keyboard and mouse pair.
fn device(port: usize) -> DeviceId {
    if port == 0 {
        DeviceId(1)
    } else {
        DeviceId(0x100 + (port - 1) as u64)
    }
}

impl LocalLobby {
    pub(crate) fn is_gamepad(&self, port: usize) -> bool {
        self.model
            .devices()
            .controller(device(port))
            .is_some_and(|device| device.kind == DeviceKind::Gamepad)
    }

    pub(crate) fn connected(&self, port: usize) -> bool {
        self.model.devices().controller(device(port)).is_some()
    }

    /// A new endpoint on a vacated guest port must join for itself.
    fn replace_source(&mut self, port: usize, key: Option<std::sync::Arc<str>>) {
        if self.midi_sources[port] == key {
            return;
        }
        self.midi_sources[port] = key;
        self.midi_hints[port] = None;
        self.model.disconnect_controller(device(port));
        if let Some(id) = self.player(port).map(|player| player.id) {
            let _ = self.model.back(id);
        }
        self.controls.reset(port);
        self.connections_changed = true;
    }

    pub fn midi_connection(
        &mut self,
        port: usize,
        key: std::sync::Arc<str>,
        profile: crate::midi_profiles::Profile,
        number: usize,
    ) {
        let Some(role) = profile.preferred_role() else {
            self.connection(port, None);
            return;
        };
        self.replace_source(port, Some(key));
        self.midi_hints[port] = Some(selector::MidiHints::new(number, &profile.bindings));
        let id = device(port);
        let kind = DeviceKind::Midi(role);
        let roles = PerformanceRole::ALL
            .into_iter()
            .filter(|role| profile.supports(*role));
        if self.model.devices().controller(id).is_some_and(|current| {
            current.kind == kind
                && PerformanceRole::ALL
                    .into_iter()
                    .all(|role| current.bindings.contains(&role) == profile.supports(role))
        }) {
            return;
        }
        self.connections_changed = true;
        self.controls.reset(port);
        self.model
            .connect_controller(ControlDevice::new(id, kind, roles));
    }

    pub fn connection(&mut self, port: usize, kind: Option<DeviceKind>) {
        self.replace_source(port, None);
        let id = device(port);
        if self.model.devices().controller(id).map(|c| c.kind) == kind {
            return;
        }
        self.connections_changed = true;
        self.controls.reset(port);
        if let Some(kind) = kind {
            use PerformanceRole::*;
            let bindings: &[_] = match kind {
                DeviceKind::Midi(ref role) => std::slice::from_ref(role),
                DeviceKind::Drums => &[Drums],
                DeviceKind::Guitar => &[Guitar, Bass],
                DeviceKind::KeyboardMouse | DeviceKind::Gamepad => &[Guitar, Bass, Drums, Vocals],
            };
            self.model
                .connect_controller(ControlDevice::new(id, kind, bindings.iter().copied()));
        } else {
            self.model.disconnect_controller(id);
        }
    }

    pub fn observe(&mut self, next: Observation) {
        self.transitioning = next == Observation::Transition;
        self.busy = self.transitioning || next == Observation::Unavailable;
        if self.busy {
            self.controls.click = None;
            self.controls.pressed = None;
            return;
        }
        if next == self.last && !self.connections_changed {
            return;
        }
        let previous = self.last;
        if let Err(error) = self.reconcile(next) {
            eprintln!("[lobby] Could not update local membership: {error:?}");
            return;
        }
        self.last = next;
        self.connections_changed = false;
        if trace_enabled() {
            match next {
                Observation::Lobby(seats) => {
                    eprintln!("[lobby] participants={}", self.model.participants().len());
                    for (seat, member) in seats.iter().enumerate() {
                        if let Some(user) = member {
                            let owner = self.model.controller_owner(device(user.port));
                            eprintln!(
                                "[lobby] seat={seat} port={} owner={owner:?} family={:?} track={:?} load={}",
                                user.port, user.family, user.track, user.ready_to_load
                            );
                        }
                    }
                }
                _ if matches!(previous, Observation::Lobby(_)) => {
                    eprintln!("[lobby] snapshot inactive")
                }
                _ => {}
            }
        }
    }

    fn reconcile(&mut self, next: Observation) -> Result<(), LobbyError> {
        if !matches!(next, Observation::Lobby(_)) {
            self.seat_profiles = None;
            self.controls.mic_focus = [None; PORT_COUNT];
        }
        // Loading, gameplay and pause have no matchmaking screen. Only a
        // lineup admitted by Start can carry a local session through them.
        if next == Observation::Outside && self.local && self.parts.owners().next().is_some() {
            return Ok(());
        }
        if matches!(
            next,
            Observation::LocalMenu | Observation::MainMenu | Observation::Lobby(_)
        ) {
            self.playing_drums = None;
        }
        if matches!(
            next,
            Observation::Outside
                | Observation::Intro
                | Observation::Title(_)
                | Observation::LocalMenu
                | Observation::MainMenu
        ) {
            self.local = next == Observation::LocalMenu;
            self.parts = Default::default();
            self.controls = Default::default();
            self.microphones.slots.clear();
            while let Some(player) = self.model.leader() {
                self.model.back(player)?;
            }
            return Ok(());
        }
        let seats = match next {
            Observation::Lobby(seats) => seats,
            _ => return Ok(()),
        };
        if let Observation::Lobby(old) = self.last {
            self.release_departed(
                &seats,
                old.iter().flatten().map(|user| (user.port, user.id)),
            )?;
        } else {
            let lineup = std::mem::take(&mut self.parts);
            self.release_departed(&seats, lineup.owners())?;
        }
        for user in seats.iter().flatten() {
            let id = device(user.port);
            if self.model.devices().controller(id).is_some()
                && self.model.controller_owner(id).is_none()
            {
                self.model.join(id)?;
            }
            self.controls.acknowledge(user.port);
        }
        Ok(())
    }

    fn release_departed(
        &mut self,
        seats: &Seats,
        previous: impl Iterator<Item = (usize, [u8; 16])>,
    ) -> Result<(), LobbyError> {
        for (port, id) in previous {
            if seats
                .iter()
                .flatten()
                .any(|new| new.port == port && new.id == id)
            {
                continue;
            }
            if let Some(owner) = self.model.controller_owner(device(port)) {
                if self.model.participant(owner)?.ready {
                    self.model.back(owner)?;
                }
                if !self.local || !self.controls.drafting[port] {
                    self.model.back(owner)?;
                }
            }
        }
        Ok(())
    }
}

pub(crate) fn trace_enabled() -> bool {
    static TRACE: LazyLock<bool> =
        LazyLock::new(|| std::env::var("BAND_LOBBY_TRACE").as_deref() == Ok("1"));
    *TRACE
}
