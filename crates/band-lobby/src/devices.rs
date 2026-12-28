use crate::{LobbyButtons, LobbyError, PerformanceRole};
use std::collections::{BTreeMap, BTreeSet};

/// Stable host identity for one independently controllable input source.
/// Keyboard and mouse share a single ID. Identical pads get different IDs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct DeviceId(pub u64);

/// A single assignable channel, even on a multichannel audio interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MicrophoneChannel {
    pub endpoint: u64,
    pub channel: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceKind {
    KeyboardMouse,
    Midi(PerformanceRole),
    Gamepad,
    Guitar,
    Drums,
}

impl DeviceKind {
    pub fn preferred_role(self) -> PerformanceRole {
        match self {
            Self::KeyboardMouse | Self::Gamepad | Self::Guitar => PerformanceRole::Guitar,
            Self::Drums => PerformanceRole::Drums,
            Self::Midi(role) => role,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ControlDevice {
    pub id: DeviceId,
    pub kind: DeviceKind,
    /// Roles with a usable mapping supplied by the host. The kind only
    /// recommends the initial selection and never restricts these mappings.
    pub bindings: BTreeSet<PerformanceRole>,
}

impl ControlDevice {
    pub fn new(
        id: DeviceId,
        kind: DeviceKind,
        bindings: impl IntoIterator<Item = PerformanceRole>,
    ) -> Self {
        Self {
            id,
            kind,
            bindings: bindings.into_iter().collect(),
        }
    }
}

#[derive(Debug)]
struct ConnectedController {
    device: ControlDevice,
    previous: LobbyButtons,
}

/// Connected sources, including devices whose owners have yet to join.
/// Mutations go through BandLobby to invalidate affected reservations.
#[derive(Debug, Default)]
pub struct DeviceRegistry {
    controls: BTreeMap<DeviceId, ConnectedController>,
    pub(crate) microphones: BTreeSet<MicrophoneChannel>,
}

impl DeviceRegistry {
    pub fn controllers(&self) -> impl Iterator<Item = &ControlDevice> {
        self.controls.values().map(|entry| &entry.device)
    }

    pub fn controller(&self, id: DeviceId) -> Option<&ControlDevice> {
        self.controls.get(&id).map(|entry| &entry.device)
    }

    pub(crate) fn connect(&mut self, device: ControlDevice, claimed: bool) {
        let previous = if claimed {
            LobbyButtons::HELD
        } else {
            LobbyButtons::default()
        };
        self.controls
            .insert(device.id, ConnectedController { device, previous });
    }

    pub(crate) fn disconnect(&mut self, id: DeviceId) {
        self.controls.remove(&id);
    }

    pub(crate) fn sample(
        &mut self,
        id: DeviceId,
        buttons: LobbyButtons,
    ) -> Result<LobbyButtons, LobbyError> {
        let entry = self
            .controls
            .get_mut(&id)
            .ok_or(LobbyError::DeviceDisconnected(id))?;
        Ok(std::mem::replace(&mut entry.previous, buttons))
    }

    pub fn microphones(&self) -> impl Iterator<Item = MicrophoneChannel> + '_ {
        self.microphones.iter().copied()
    }

    pub fn has_microphone(&self, channel: MicrophoneChannel) -> bool {
        self.microphones.contains(&channel)
    }
}
