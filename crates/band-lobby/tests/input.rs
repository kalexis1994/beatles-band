use band_lobby::{
    BandLobby, ControlDevice, DeviceId, DeviceKind, LobbyButtons, LobbyError, PerformanceRole,
    SessionStatus,
};

const RELEASED: LobbyButtons = LobbyButtons {
    left: false,
    right: false,
    confirm: false,
    back: false,
};
const CONFIRM: LobbyButtons = LobbyButtons {
    confirm: true,
    ..RELEASED
};
const BACK: LobbyButtons = LobbyButtons {
    back: true,
    ..RELEASED
};
const LEFT: LobbyButtons = LobbyButtons {
    left: true,
    ..RELEASED
};
const DESKTOP: DeviceId = DeviceId(7);
const PAD: DeviceId = DeviceId(1);

fn local_lobby() -> BandLobby {
    let mut lobby = BandLobby::default();
    lobby.connect_controller(ControlDevice::new(
        DESKTOP,
        DeviceKind::KeyboardMouse,
        PerformanceRole::ALL,
    ));
    lobby.connect_controller(ControlDevice::new(
        PAD,
        DeviceKind::Gamepad,
        PerformanceRole::ALL,
    ));
    lobby
}

#[test]
fn held_buttons_cannot_join_and_confirm_or_cancel_and_leave_in_one_press() -> Result<(), LobbyError>
{
    let mut lobby = local_lobby();
    lobby.update_buttons(PAD, LEFT)?;
    assert!(lobby.participants().is_empty());
    lobby.update_buttons(PAD, CONFIRM)?;
    let id = lobby.leader().ok_or(LobbyError::Empty)?;
    lobby.update_buttons(PAD, CONFIRM)?;
    assert!(!lobby.participant(id)?.ready);
    lobby.update_buttons(PAD, LEFT)?;
    lobby.update_buttons(PAD, LEFT)?;
    assert_eq!(lobby.participant(id)?.role, PerformanceRole::Vocals);
    for _ in 0..2 {
        lobby.update_buttons(PAD, RELEASED)?;
        lobby.update_buttons(PAD, LEFT)?;
    }
    assert_eq!(lobby.participant(id)?.role, PerformanceRole::Bass);
    lobby.update_buttons(PAD, CONFIRM)?;
    lobby.request_start(id, SessionStatus::Idle)?;
    lobby.update_buttons(
        PAD,
        LobbyButtons {
            back: true,
            ..CONFIRM
        },
    )?;
    lobby.update_buttons(PAD, BACK)?;
    assert!(!lobby.participant(id)?.ready);
    lobby.update_buttons(PAD, RELEASED)?;
    lobby.update_buttons(PAD, BACK)?;
    assert!(lobby.participants().is_empty());
    Ok(())
}

#[test]
fn contested_press_is_consumed_and_cannot_steal_a_released_role() -> Result<(), LobbyError> {
    let mut lobby = local_lobby();
    for device in [DESKTOP, PAD] {
        lobby.update_buttons(device, CONFIRM)?;
        lobby.update_buttons(device, RELEASED)?;
    }
    let first = lobby.leader().ok_or(LobbyError::Empty)?;
    lobby.update_buttons(DESKTOP, CONFIRM)?;
    assert_eq!(
        lobby.update_buttons(PAD, CONFIRM),
        Err(LobbyError::RoleFull(PerformanceRole::Guitar))
    );
    lobby.update_buttons(DESKTOP, BACK)?;
    lobby.update_buttons(PAD, CONFIRM)?;
    assert_eq!(lobby.reservations(PerformanceRole::Guitar).count(), 0);
    for _ in 0..3 {
        lobby.update_buttons(DESKTOP, RELEASED)?;
        lobby.update_buttons(DESKTOP, LEFT)?;
    }
    lobby.update_buttons(DESKTOP, CONFIRM)?;
    lobby.update_buttons(PAD, RELEASED)?;
    lobby.update_buttons(PAD, CONFIRM)?;
    let lineup = lobby.request_start(first, SessionStatus::Idle)?;
    assert_eq!(lineup.bass.map(|player| player.controls), Some(DESKTOP));
    assert_eq!(lineup.guitar.map(|player| player.controls), Some(PAD));
    Ok(())
}

#[test]
fn a_controller_returning_with_confirm_held_must_release_it_first() -> Result<(), LobbyError> {
    let mut lobby = local_lobby();
    let id = lobby.join(PAD)?;
    lobby.update_buttons(PAD, CONFIRM)?;
    lobby.disconnect_controller(PAD);
    assert_eq!(
        lobby.update_buttons(PAD, CONFIRM),
        Err(LobbyError::DeviceDisconnected(PAD))
    );
    lobby.connect_controller(ControlDevice::new(
        PAD,
        DeviceKind::Gamepad,
        PerformanceRole::ALL,
    ));
    lobby.update_buttons(PAD, CONFIRM)?;
    assert!(!lobby.participant(id)?.ready);
    lobby.update_buttons(PAD, RELEASED)?;
    lobby.update_buttons(PAD, CONFIRM)?;
    assert!(lobby.participant(id)?.ready);
    Ok(())
}
