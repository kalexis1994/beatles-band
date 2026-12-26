use super::*;

fn member(port: usize, id: u8) -> Option<Member> {
    Some(Member {
        port,
        id: [id; 16],
        family: Family::Strings,
        track: None,
        ready_to_load: false,
    })
}

#[test]
fn participants_follow_native_joins_and_keep_identity_when_seats_move() {
    let mut lobby = LocalLobby::default();
    lobby.connection(0, Some(DeviceKind::KeyboardMouse));
    lobby.connection(1, Some(DeviceKind::Gamepad));
    lobby.observe(Observation::Lobby([None; 4]));
    assert!(lobby.model.participants().is_empty());
    let pad = member(1, 7);
    let desktop = member(0, 4);
    lobby.observe(Observation::Lobby([None, None, None, pad]));
    let first = lobby.model.leader().unwrap();
    assert_eq!(lobby.model.controller_owner(device(1)), Some(first));
    lobby.observe(Observation::Lobby([desktop, None, None, pad]));
    let second = lobby.model.controller_owner(device(0)).unwrap();
    assert_ne!(first, second);
    lobby.observe(Observation::Unavailable);
    lobby.observe(Observation::Lobby([pad, None, None, desktop]));
    assert_eq!(lobby.model.leader(), Some(first));
    assert_eq!(lobby.model.controller_owner(device(0)), Some(second));
    lobby.observe(Observation::Unavailable);
    let remaining = Observation::Lobby([None, None, None, desktop]);
    assert_eq!(lobby.model.leader(), Some(first));
    assert_eq!(lobby.model.participants().len(), 2);
    lobby.observe(remaining);
    assert_eq!(lobby.model.leader(), Some(second));
    lobby.observe(Observation::Outside);
    assert!(lobby.model.participants().is_empty());
}

#[test]
fn a_late_device_and_reconnection_do_not_copy_native_readiness() {
    let mut lobby = LocalLobby::default();
    let mut user = member(1, 3).unwrap();
    user.track = Some(PerformanceRole::Bass);
    user.ready_to_load = true;
    let joined = Observation::Lobby([None, None, None, Some(user)]);
    lobby.observe(joined);
    assert!(lobby.model.participants().is_empty());
    lobby.connection(1, Some(DeviceKind::Gamepad));
    lobby.observe(joined);
    let id = lobby.model.leader().unwrap();
    assert!(!lobby.model.participant(id).unwrap().ready);
    lobby.connection(1, None);
    lobby.observe(joined);
    assert!(lobby.model.can_confirm(id).is_err());
    lobby.connection(1, Some(DeviceKind::Gamepad));
    lobby.observe(joined);
    assert_eq!(lobby.model.leader(), Some(id));
    let replacement = Observation::Lobby([member(1, 8), None, None, None]);
    lobby.observe(replacement);
    assert_ne!(lobby.model.leader(), Some(id));
    assert_eq!(lobby.model.participants().len(), 1);
}
