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
    /// Left to right from the audience. Device preferences and native seats
    /// are independent of this presentation and navigation order.
    pub const ALL: [Self; 4] = [Self::Bass, Self::Drums, Self::Vocals, Self::Guitar];

    pub const fn capacity(self) -> usize {
        match self {
            Self::Guitar | Self::Bass | Self::Drums => 1,
            Self::Vocals => 3,
        }
    }

    /// Directional input and the visible arrows share the same column order.
    pub fn adjacent(self, direction: Direction) -> Option<Self> {
        let column = Self::ALL.iter().position(|role| *role == self)?;
        let next = match direction {
            Direction::Left => column.checked_sub(1)?,
            Direction::Right => column + 1,
        };
        Self::ALL.get(next).copied()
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
