use crate::{DeviceId, MicrophoneChannel};

/// Unique within a lobby, including across departures and late input events.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ParticipantId(pub(crate) u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PerformanceRole {
    Guitar,
    Bass,
    Drums,
    Vocals,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Left,
    Right,
}

impl PerformanceRole {
    pub const ALL: [Self; 4] = [Self::Guitar, Self::Bass, Self::Drums, Self::Vocals];

    pub const fn capacity(self) -> usize {
        match self {
            Self::Guitar | Self::Bass | Self::Drums => 1,
            Self::Vocals => 3,
        }
    }

    pub fn adjacent(self, direction: Direction) -> Self {
        use Direction::*;
        use PerformanceRole::*;
        match (self, direction) {
            (Guitar, Right) | (Drums, Left) => Bass,
            (Bass, Right) | (Vocals, Left) => Drums,
            (Drums, Right) | (Guitar, Left) => Vocals,
            (Vocals, Right) | (Bass, Left) => Guitar,
        }
    }
}

/// A singer can share the section's menu controls and join with just a mic.
/// A ready participant holds one reservation for their chosen role.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Participant {
    pub id: ParticipantId,
    pub controls: Option<DeviceId>,
    pub role: PerformanceRole,
    pub microphone: Option<MicrophoneChannel>,
    pub ready: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackAction {
    ReservationReleased,
    LeftLobby,
}
