use band_lobby::{
    BandLobby, ControlDevice, DeviceId, DeviceKind, LobbyError, PerformanceRole, SessionStatus,
};

#[test]
fn disconnected_controls_preserve_identity_and_require_fresh_confirmation() -> Result<(), LobbyError>
{
    let mut lobby = BandLobby::default();
    let id = DeviceId(8);
    let controls = ControlDevice::new(id, DeviceKind::Gamepad, PerformanceRole::ALL);
    assert_eq!(lobby.join(id), Err(LobbyError::DeviceDisconnected(id)));
    lobby.connect_controller(controls.clone());
    let player = lobby.join(id)?;
    lobby.select(player, PerformanceRole::Bass)?;
    lobby.confirm(player)?;
    lobby.connect_controller(controls.clone());
    assert!(lobby.participant(player)?.ready);
    lobby.disconnect_controller(id);
    assert_eq!(
        lobby.request_start(player, SessionStatus::Idle),
        Err(LobbyError::DeviceDisconnected(id))
    );
    assert_eq!(
        lobby.reassign_controller(player, id),
        Err(LobbyError::DeviceDisconnected(id))
    );
    lobby.connect_controller(controls);
    assert_eq!(lobby.controller_owner(id), Some(player));
    assert_eq!(lobby.participant(player)?.role, PerformanceRole::Bass);
    assert_eq!(
        lobby.request_start(player, SessionStatus::Idle),
        Err(LobbyError::NotReady(player))
    );
    lobby.confirm(player)?;
    lobby.connect_controller(ControlDevice::new(
        id,
        DeviceKind::Gamepad,
        [PerformanceRole::Guitar],
    ));
    assert!(!lobby.participant(player)?.ready);
    assert_eq!(
        lobby.confirm(player),
        Err(LobbyError::MissingBinding(id, PerformanceRole::Bass))
    );
    Ok(())
}

#[test]
fn replacing_one_controller_never_steals_another_or_moves_their_cursor() -> Result<(), LobbyError> {
    let mut lobby = BandLobby::default();
    for n in 1..=3 {
        lobby.connect_controller(ControlDevice::new(
            DeviceId(n),
            DeviceKind::Gamepad,
            PerformanceRole::ALL,
        ));
    }
    let player = lobby.join(DeviceId(1))?;
    let drummer = lobby.join(DeviceId(2))?;
    lobby.select(drummer, PerformanceRole::Drums)?;
    lobby.confirm(player)?;
    lobby.confirm(drummer)?;
    assert_eq!(
        lobby.join(DeviceId(1)),
        Err(LobbyError::DeviceClaimed(player))
    );
    assert_eq!(
        lobby.reassign_controller(drummer, DeviceId(1)),
        Err(LobbyError::DeviceClaimed(player))
    );
    assert!(lobby.participant(drummer)?.ready);
    lobby.disconnect_controller(DeviceId(2));
    lobby.reassign_controller(drummer, DeviceId(3))?;
    assert!(lobby.participant(player)?.ready);
    assert!(!lobby.participant(drummer)?.ready);
    assert_eq!(lobby.controller_owner(DeviceId(2)), None);
    lobby.confirm(drummer)?;
    let lineup = lobby.request_start(player, SessionStatus::Idle)?;
    assert_eq!(lineup.drums.map(|p| p.controls), Some(DeviceId(3)));
    Ok(())
}
