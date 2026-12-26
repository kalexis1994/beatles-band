use crate::{DeviceId, MicrophoneChannel, ParticipantId, PerformanceRole};

/// Rejected operations preserve selections and reservations. The UI can localize
/// these reasons and identify the participant blocking progression.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LobbyError {
    Empty,
    Full,
    UnknownParticipant(ParticipantId),
    DeviceDisconnected(DeviceId),
    DeviceClaimed(ParticipantId),
    NeedsController(ParticipantId),
    MissingBinding(DeviceId, PerformanceRole),
    NotVocalist(ParticipantId),
    MissingMicrophone(ParticipantId),
    MicrophoneDisconnected(MicrophoneChannel),
    MicrophoneClaimed(ParticipantId),
    RoleFull(PerformanceRole),
    AlreadyReady(ParticipantId),
    NotReady(ParticipantId),
    NeedsVocalController,
    LeaderOnly,
    SessionBusy,
    ParticipantIdsExhausted,
}
