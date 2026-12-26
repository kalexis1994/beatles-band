use crate::{
    BackAction, DeviceId, DeviceRegistry, Direction, LobbyError, MicrophoneChannel, Participant,
    ParticipantId, PerformanceRole,
};

/// Apply commands in input order. Only a successful confirmation reserves
/// a role. A second confirmation sees the first one's reservation immediately.
#[derive(Debug, Default)]
pub struct BandLobby {
    pub(crate) devices: DeviceRegistry,
    pub(crate) participants: Vec<Participant>,
    last_id: u64,
}

impl BandLobby {
    pub fn devices(&self) -> &DeviceRegistry {
        &self.devices
    }

    /// Join order is stable across role changes and controller replacements.
    pub fn participants(&self) -> &[Participant] {
        &self.participants
    }

    pub fn participant(&self, id: ParticipantId) -> Result<&Participant, LobbyError> {
        self.participants
            .iter()
            .find(|player| player.id == id)
            .ok_or(LobbyError::UnknownParticipant(id))
    }

    pub(crate) fn participant_mut(
        &mut self,
        id: ParticipantId,
    ) -> Result<&mut Participant, LobbyError> {
        self.participants
            .iter_mut()
            .find(|player| player.id == id)
            .ok_or(LobbyError::UnknownParticipant(id))
    }

    pub fn controller_owner(&self, device: DeviceId) -> Option<ParticipantId> {
        self.participants
            .iter()
            .find(|player| player.controls == Some(device))
            .map(|player| player.id)
    }

    pub fn leader(&self) -> Option<ParticipantId> {
        self.participants
            .iter()
            .find(|player| player.controls.is_some())
            .map(|player| player.id)
    }

    pub fn join(&mut self, device: DeviceId) -> Result<ParticipantId, LobbyError> {
        let controls = self.check_controller(device, None)?;
        self.add_participant(Some(device), controls.kind.preferred_role(), None)
    }

    /// Additional singers can confirm through shared menu controls.
    pub fn join_singer(
        &mut self,
        microphone: MicrophoneChannel,
    ) -> Result<ParticipantId, LobbyError> {
        self.check_microphone(microphone, None)?;
        self.add_participant(None, PerformanceRole::Vocals, Some(microphone))
    }

    fn add_participant(
        &mut self,
        controls: Option<DeviceId>,
        role: PerformanceRole,
        microphone: Option<MicrophoneChannel>,
    ) -> Result<ParticipantId, LobbyError> {
        let capacity: usize = PerformanceRole::ALL
            .into_iter()
            .map(PerformanceRole::capacity)
            .sum();
        if self.participants.len() >= capacity {
            return Err(LobbyError::Full);
        }
        self.last_id = self
            .last_id
            .checked_add(1)
            .ok_or(LobbyError::ParticipantIdsExhausted)?;
        let id = ParticipantId(self.last_id);
        self.participants.push(Participant {
            id,
            controls,
            role,
            microphone,
            ready: false,
        });
        Ok(id)
    }

    pub fn move_selection(
        &mut self,
        id: ParticipantId,
        direction: Direction,
    ) -> Result<(), LobbyError> {
        let role = self.participant(id)?.role;
        self.select(id, role.adjacent(direction).unwrap_or(role))
    }

    /// Pointer selection and directional movement obey the same rules.
    pub fn select(&mut self, id: ParticipantId, role: PerformanceRole) -> Result<(), LobbyError> {
        let player = self.participant_mut(id)?;
        if player.ready {
            return Err(LobbyError::AlreadyReady(id));
        }
        if role != PerformanceRole::Vocals {
            if player.controls.is_none() {
                return Err(LobbyError::NeedsController(id));
            }
            player.microphone = None;
        }
        player.role = role;
        Ok(())
    }

    pub fn reservations(&self, role: PerformanceRole) -> impl Iterator<Item = ParticipantId> + '_ {
        self.participants
            .iter()
            .filter(move |player| player.ready && player.role == role)
            .map(|player| player.id)
    }

    /// The view can query the same rejection reason before rendering Ready.
    pub fn can_confirm(&self, id: ParticipantId) -> Result<(), LobbyError> {
        let player = self.participant(id)?;
        if player.ready {
            return Err(LobbyError::AlreadyReady(id));
        }
        if self.reservations(player.role).count() >= player.role.capacity() {
            return Err(LobbyError::RoleFull(player.role));
        }
        self.check_sources(player)
    }

    pub fn confirm(&mut self, id: ParticipantId) -> Result<(), LobbyError> {
        self.can_confirm(id)?;
        self.participant_mut(id)?.ready = true;
        Ok(())
    }

    pub fn back(&mut self, id: ParticipantId) -> Result<BackAction, LobbyError> {
        let player = self.participant_mut(id)?;
        if player.ready {
            player.ready = false;
            return Ok(BackAction::ReservationReleased);
        }
        self.participants.retain(|other| other.id != id);
        Ok(BackAction::LeftLobby)
    }
}
