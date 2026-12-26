#![doc = include_str!("../README.md")]
mod connections;
mod devices;
mod error;
mod input;
mod lineup;
mod lobby;
mod selection;

pub use devices::{ControlDevice, DeviceId, DeviceKind, DeviceRegistry, MicrophoneChannel};
pub use error::LobbyError;
pub use input::LobbyButtons;
pub use lineup::{Lineup, Performer, SessionStatus, Singer, VocalSection};
pub use lobby::BandLobby;
pub use selection::{BackAction, Direction, Participant, ParticipantId, PerformanceRole};
