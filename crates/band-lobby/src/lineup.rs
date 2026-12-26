use crate::{
    BandLobby, DeviceId, LobbyError, MicrophoneChannel, Participant, ParticipantId, PerformanceRole,
};

/// The adapter supplies a fresh session status when the leader presses Start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionStatus {
    Idle,
    Busy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Performer {
    pub participant: ParticipantId,
    pub controls: DeviceId,
}

impl TryFrom<&Participant> for Performer {
    type Error = LobbyError;

    fn try_from(player: &Participant) -> Result<Self, Self::Error> {
        Ok(Self {
            participant: player.id,
            controls: player
                .controls
                .ok_or(LobbyError::NeedsController(player.id))?,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Singer {
    pub participant: ParticipantId,
    pub microphone: MicrophoneChannel,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VocalSection {
    pub menu_owner: Performer,
    pub singers: Vec<Singer>,
}

/// A proposed lineup for one attempt to continue. The adapter still needs
/// to verify native joins, track assignment and song-specific options.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lineup {
    pub guitar: Option<Performer>,
    pub bass: Option<Performer>,
    pub drums: Option<Performer>,
    pub vocals: Option<VocalSection>,
}

impl BandLobby {
    /// Validate at the time of the request. Never cache permission to start
    /// across a disconnect, reservation change or native session operation.
    pub fn request_start(
        &self,
        requester: ParticipantId,
        session: SessionStatus,
    ) -> Result<Lineup, LobbyError> {
        if self.participants.is_empty() {
            return Err(LobbyError::Empty);
        }
        let leader = self.leader().ok_or(LobbyError::NeedsVocalController)?;
        if requester != leader {
            return Err(LobbyError::LeaderOnly);
        }
        if session == SessionStatus::Busy {
            return Err(LobbyError::SessionBusy);
        }

        let mut lineup = Lineup {
            guitar: None,
            bass: None,
            drums: None,
            vocals: None,
        };
        let mut singers = Vec::new();
        let mut menu_owner = None;
        for player in self.participants() {
            self.check_sources(player)?;
            if !player.ready {
                return Err(LobbyError::NotReady(player.id));
            }
            match player.role {
                PerformanceRole::Guitar => lineup.guitar = Some(player.try_into()?),
                PerformanceRole::Bass => lineup.bass = Some(player.try_into()?),
                PerformanceRole::Drums => lineup.drums = Some(player.try_into()?),
                PerformanceRole::Vocals => {
                    if menu_owner.is_none() && player.controls.is_some() {
                        menu_owner = Some(player.try_into()?);
                    }
                    singers.push(Singer {
                        participant: player.id,
                        microphone: player
                            .microphone
                            .ok_or(LobbyError::MissingMicrophone(player.id))?,
                    });
                }
            }
        }
        if !singers.is_empty() {
            lineup.vocals = Some(VocalSection {
                menu_owner: menu_owner.ok_or(LobbyError::NeedsVocalController)?,
                singers,
            });
        }
        Ok(lineup)
    }
}
