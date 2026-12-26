use PerformanceRole::*;
use band_lobby::{
    BackAction, BandLobby, ControlDevice, DeviceId, DeviceKind, Direction, LobbyError,
    PerformanceRole, SessionStatus,
};

fn controller(number: u64, kind: DeviceKind) -> ControlDevice {
    ControlDevice::new(DeviceId(number), kind, PerformanceRole::ALL)
}

#[test]
fn device_kind_only_suggests_a_role_and_unclaimed_devices_do_not_block_start()
-> Result<(), LobbyError> {
    let mut lobby = BandLobby::default();
    for (number, kind, suggested) in [
        (7, DeviceKind::KeyboardMouse, Guitar),
        (1, DeviceKind::Gamepad, Guitar),
        (2, DeviceKind::Guitar, Guitar),
        (3, DeviceKind::Drums, Drums),
    ] {
        lobby.connect_controller(controller(number, kind));
        let player = lobby.join(DeviceId(number))?;
        assert_eq!(lobby.participant(player)?.role, suggested);
        assert_eq!(lobby.back(player)?, BackAction::LeftLobby);
    }
    assert_eq!(lobby.devices().controllers().count(), 4);
    assert!(lobby.participants().is_empty());
    let player = lobby.join(DeviceId(7))?;
    lobby.select(player, Drums)?;
    lobby.confirm(player)?;
    let lineup = lobby.request_start(player, SessionStatus::Idle)?;
    assert_eq!(lineup.drums.map(|p| p.controls), Some(DeviceId(7)));
    assert!(lineup.guitar.is_none());
    Ok(())
}

#[test]
fn first_confirmation_wins_in_both_orders_without_a_silent_bass_swap() -> Result<(), LobbyError> {
    for reverse in [false, true] {
        let mut lobby = BandLobby::default();
        lobby.connect_controller(controller(8, DeviceKind::KeyboardMouse));
        lobby.connect_controller(controller(2, DeviceKind::Gamepad));
        let leader = lobby.join(DeviceId(8))?;
        let guest = lobby.join(DeviceId(2))?;
        let (first, second) = if reverse {
            (guest, leader)
        } else {
            (leader, guest)
        };
        assert_eq!(lobby.reservations(Guitar).count(), 0);
        lobby.confirm(first)?;
        assert_eq!(lobby.confirm(second), Err(LobbyError::RoleFull(Guitar)));
        assert_eq!(lobby.reservations(Guitar).collect::<Vec<_>>(), [first]);
        assert_eq!(lobby.participant(second)?.role, Guitar);
        assert_eq!(
            lobby.request_start(leader, SessionStatus::Idle),
            Err(LobbyError::NotReady(second))
        );
        assert_eq!(
            lobby.select(first, Bass),
            Err(LobbyError::AlreadyReady(first))
        );
        for role in [Vocals, Drums, Bass] {
            lobby.move_selection(second, Direction::Left)?;
            assert_eq!(lobby.participant(second)?.role, role);
        }
        lobby.confirm(second)?;
        assert_eq!(
            lobby.request_start(guest, SessionStatus::Idle),
            Err(LobbyError::LeaderOnly)
        );
        assert_eq!(
            lobby.request_start(leader, SessionStatus::Busy),
            Err(LobbyError::SessionBusy)
        );
        let lineup = lobby.request_start(leader, SessionStatus::Idle)?;
        assert_eq!(lineup.guitar.map(|p| p.participant), Some(first));
        assert_eq!(lineup.bass.map(|p| p.participant), Some(second));
    }
    Ok(())
}

#[test]
fn back_releases_before_leaving_and_late_input_cannot_claim_a_new_player() -> Result<(), LobbyError>
{
    let mut lobby = BandLobby::default();
    for n in [1, 2] {
        lobby.connect_controller(controller(n, DeviceKind::Gamepad));
    }
    let first = lobby.join(DeviceId(1))?;
    let other = lobby.join(DeviceId(2))?;
    lobby.confirm(first)?;
    assert_eq!(lobby.back(first)?, BackAction::ReservationReleased);
    assert_eq!(lobby.leader(), Some(first));
    lobby.confirm(other)?;
    assert_eq!(lobby.back(first)?, BackAction::LeftLobby);
    assert_eq!(lobby.leader(), Some(other));
    let returning = lobby.join(DeviceId(1))?;
    assert_ne!(returning, first);
    assert_eq!(
        lobby.confirm(first),
        Err(LobbyError::UnknownParticipant(first))
    );
    lobby.back(returning)?;
    lobby.back(other)?;
    lobby.back(other)?;
    assert_eq!(
        lobby.request_start(other, SessionStatus::Idle),
        Err(LobbyError::Empty)
    );
    Ok(())
}

#[test]
fn navigation_stops_at_each_edge_and_missing_bindings_block_only_confirmation()
-> Result<(), LobbyError> {
    let mut lobby = BandLobby::default();
    let device = DeviceId(4);
    lobby.connect_controller(ControlDevice::new(device, DeviceKind::Drums, [Bass]));
    let player = lobby.join(device)?;
    assert_eq!(
        lobby.confirm(player),
        Err(LobbyError::MissingBinding(device, Drums))
    );
    for role in [Vocals, Guitar, Guitar] {
        lobby.move_selection(player, Direction::Right)?;
        assert_eq!(lobby.participant(player)?.role, role);
    }
    for role in [Vocals, Drums, Bass, Bass] {
        lobby.move_selection(player, Direction::Left)?;
        assert_eq!(lobby.participant(player)?.role, role);
    }
    lobby.confirm(player)?;
    Ok(())
}
