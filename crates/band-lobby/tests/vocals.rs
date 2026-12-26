use PerformanceRole::*;
use band_lobby::{
    BandLobby, ControlDevice, DeviceId, DeviceKind, LobbyError, MicrophoneChannel, ParticipantId,
    PerformanceRole, SessionStatus,
};

fn mic(channel: u16) -> MicrophoneChannel {
    MicrophoneChannel {
        endpoint: 12,
        channel,
    }
}

fn vocalist(lobby: &mut BandLobby) -> Result<ParticipantId, LobbyError> {
    lobby.connect_controller(ControlDevice::new(
        DeviceId(4),
        DeviceKind::Gamepad,
        [Vocals],
    ));
    let owner = lobby.join(DeviceId(4))?;
    lobby.select(owner, Vocals)?;
    Ok(owner)
}

#[test]
fn six_performers_share_four_native_parts_and_one_vocal_menu() -> Result<(), LobbyError> {
    let mut lobby = BandLobby::default();
    for n in 0..=3 {
        lobby.connect_microphone(mic(n));
    }
    for (index, kind) in [
        (1, DeviceKind::KeyboardMouse),
        (2, DeviceKind::Guitar),
        (3, DeviceKind::Drums),
    ] {
        lobby.connect_controller(ControlDevice::new(
            DeviceId(index),
            kind,
            PerformanceRole::ALL,
        ));
    }
    let leader = lobby.join(DeviceId(1))?;
    let bass = lobby.join(DeviceId(2))?;
    let drums = lobby.join(DeviceId(3))?;
    lobby.select(bass, Bass)?;
    let owner = vocalist(&mut lobby)?;
    lobby.assign_microphone(owner, mic(0))?;
    let harmony = lobby.join_singer(mic(1))?;
    let third = lobby.join_singer(mic(2))?;
    assert_eq!(lobby.join_singer(mic(3)), Err(LobbyError::Full));
    for id in [harmony, leader, bass, drums, owner] {
        lobby.confirm(id)?;
    }
    assert_eq!(
        lobby.request_start(leader, SessionStatus::Idle),
        Err(LobbyError::NotReady(third))
    );
    lobby.confirm(third)?;
    let lineup = lobby.request_start(leader, SessionStatus::Idle)?;
    assert_eq!(lineup.guitar.map(|p| p.participant), Some(leader));
    assert_eq!(lineup.bass.map(|p| p.participant), Some(bass));
    assert_eq!(lineup.drums.map(|p| p.participant), Some(drums));
    let section = lineup.vocals.ok_or(LobbyError::NeedsVocalController)?;
    assert_eq!(section.menu_owner.participant, owner);
    assert_eq!(
        section
            .singers
            .iter()
            .map(|s| s.microphone)
            .collect::<Vec<_>>(),
        [mic(0), mic(1), mic(2)]
    );
    Ok(())
}

#[test]
fn microphone_assignments_are_exclusive_and_survive_reconnect() -> Result<(), LobbyError> {
    let mut lobby = BandLobby::default();
    let owner = vocalist(&mut lobby)?;
    assert_eq!(
        lobby.confirm(owner),
        Err(LobbyError::MissingMicrophone(owner))
    );
    assert_eq!(
        lobby.assign_microphone(owner, mic(0)),
        Err(LobbyError::MicrophoneDisconnected(mic(0)))
    );
    lobby.connect_microphone(mic(0));
    lobby.connect_microphone(mic(1));
    lobby.assign_microphone(owner, mic(0))?;
    lobby.confirm(owner)?;
    assert_eq!(
        lobby.join_singer(mic(0)),
        Err(LobbyError::MicrophoneClaimed(owner))
    );
    let singer = lobby.join_singer(mic(1))?;
    assert_eq!(
        lobby.select(singer, Bass),
        Err(LobbyError::NeedsController(singer))
    );
    lobby.confirm(singer)?;
    assert_eq!(
        lobby.assign_microphone(owner, mic(1)),
        Err(LobbyError::MicrophoneClaimed(singer))
    );
    assert!(lobby.participant(owner)?.ready);
    lobby.disconnect_microphone(mic(1));
    assert_eq!(
        lobby.request_start(owner, SessionStatus::Idle),
        Err(LobbyError::MicrophoneDisconnected(mic(1)))
    );
    lobby.connect_microphone(mic(1));
    assert!(!lobby.participant(singer)?.ready);
    assert!(lobby.participant(owner)?.ready);
    lobby.confirm(singer)?;
    lobby.request_start(owner, SessionStatus::Idle)?;
    lobby.back(owner)?;
    lobby.select(owner, Guitar)?;
    assert_eq!(lobby.participant(owner)?.microphone, None);
    lobby.assign_microphone(singer, mic(0))?;
    assert!(!lobby.participant(singer)?.ready);
    Ok(())
}

#[test]
fn extra_singers_cannot_overbook_or_start_without_menu_controls() -> Result<(), LobbyError> {
    let mut lobby = BandLobby::default();
    for n in 0..=3 {
        lobby.connect_microphone(mic(n));
    }
    let first = lobby.join_singer(mic(0))?;
    lobby.confirm(first)?;
    assert_eq!(
        lobby.request_start(first, SessionStatus::Idle),
        Err(LobbyError::NeedsVocalController)
    );
    let owner = vocalist(&mut lobby)?;
    lobby.assign_microphone(owner, mic(1))?;
    lobby.confirm(owner)?;
    let third = lobby.join_singer(mic(2))?;
    lobby.confirm(third)?;
    let fourth = lobby.join_singer(mic(3))?;
    assert_eq!(lobby.confirm(fourth), Err(LobbyError::RoleFull(Vocals)));
    lobby.back(fourth)?;
    lobby.request_start(owner, SessionStatus::Idle)?;
    lobby.back(owner)?;
    lobby.back(owner)?;
    assert_eq!(
        lobby.request_start(first, SessionStatus::Idle),
        Err(LobbyError::NeedsVocalController)
    );
    lobby.reassign_controller(first, DeviceId(4))?;
    lobby.confirm(first)?;
    lobby.request_start(first, SessionStatus::Idle)?;
    Ok(())
}
