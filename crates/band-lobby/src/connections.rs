use crate::{
    BandLobby, ControlDevice, DeviceId, LobbyError, MicrophoneChannel, Participant, ParticipantId,
    PerformanceRole,
};

impl BandLobby {
    /// Repeated discovery of the same profile is safe. Changing the profile
    /// or losing the controller requires a fresh confirmation.
    pub fn connect_controller(&mut self, device: ControlDevice) {
        let id = device.id;
        if self.devices.controller(id) != Some(&device) {
            self.devices
                .connect(device, self.controller_owner(id).is_some());
            self.unready_controller(id);
        }
    }

    pub fn disconnect_controller(&mut self, device: DeviceId) {
        self.devices.disconnect(device);
        self.unready_controller(device);
    }

    fn unready_controller(&mut self, device: DeviceId) {
        for player in &mut self.participants {
            if player.controls == Some(device) {
                player.ready = false;
            }
        }
    }

    pub fn connect_microphone(&mut self, channel: MicrophoneChannel) {
        self.devices.microphones.insert(channel);
    }

    pub fn disconnect_microphone(&mut self, channel: MicrophoneChannel) {
        self.devices.microphones.remove(&channel);
        for player in &mut self.participants {
            if player.microphone == Some(channel) {
                player.ready = false;
            }
        }
    }

    pub(crate) fn check_controller(
        &self,
        device: DeviceId,
        owner: Option<ParticipantId>,
    ) -> Result<&ControlDevice, LobbyError> {
        if let Some(other) = self
            .controller_owner(device)
            .filter(|id| Some(*id) != owner)
        {
            return Err(LobbyError::DeviceClaimed(other));
        }
        self.devices
            .controller(device)
            .ok_or(LobbyError::DeviceDisconnected(device))
    }

    /// Replace controls without losing the participant's cursor or identity.
    pub fn reassign_controller(
        &mut self,
        id: ParticipantId,
        device: DeviceId,
    ) -> Result<(), LobbyError> {
        self.check_controller(device, Some(id))?;
        let player = self.participant_mut(id)?;
        if player.controls != Some(device) {
            player.controls = Some(device);
            player.ready = false;
        }
        Ok(())
    }

    pub(crate) fn check_microphone(
        &self,
        channel: MicrophoneChannel,
        owner: Option<ParticipantId>,
    ) -> Result<(), LobbyError> {
        if !self.devices.has_microphone(channel) {
            return Err(LobbyError::MicrophoneDisconnected(channel));
        }
        if let Some(other) = self
            .participants
            .iter()
            .find(|player| Some(player.id) != owner && player.microphone == Some(channel))
        {
            return Err(LobbyError::MicrophoneClaimed(other.id));
        }
        Ok(())
    }

    pub fn assign_microphone(
        &mut self,
        id: ParticipantId,
        channel: MicrophoneChannel,
    ) -> Result<(), LobbyError> {
        if self.participant(id)?.role != PerformanceRole::Vocals {
            return Err(LobbyError::NotVocalist(id));
        }
        self.check_microphone(channel, Some(id))?;
        let player = self.participant_mut(id)?;
        if player.microphone != Some(channel) {
            player.microphone = Some(channel);
            player.ready = false;
        }
        Ok(())
    }

    pub(crate) fn check_sources(&self, player: &Participant) -> Result<(), LobbyError> {
        if let Some(device) = player.controls {
            let controls = self
                .devices
                .controller(device)
                .ok_or(LobbyError::DeviceDisconnected(device))?;
            if !controls.bindings.contains(&player.role) {
                return Err(LobbyError::MissingBinding(device, player.role));
            }
        } else if player.role != PerformanceRole::Vocals {
            return Err(LobbyError::NeedsController(player.id));
        }
        if player.role == PerformanceRole::Vocals {
            let channel = player
                .microphone
                .ok_or(LobbyError::MissingMicrophone(player.id))?;
            self.check_microphone(channel, Some(player.id))?;
        }
        Ok(())
    }
}
