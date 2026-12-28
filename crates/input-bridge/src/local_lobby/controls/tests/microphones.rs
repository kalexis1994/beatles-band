use super::*;
use microphone_input::{Endpoint, EndpointId};

fn plug(lobby: &mut LocalLobby, ids: &[u64]) {
    for &endpoint in ids {
        lobby
            .model
            .connect_microphone(band_lobby::MicrophoneChannel {
                endpoint,
                channel: 0,
            });
    }
    lobby.microphones.update(ids.iter().map(|&id| Endpoint {
        id: EndpointId(id),
        name: format!("Microphone {id}"),
        channels: 2,
    }));
}

#[test]
fn clicking_a_moved_column_never_claims_the_keyboard_or_retargets_after_hotplug() {
    let mut lobby = setup();
    press(&mut lobby, 1, CONFIRM);
    press(&mut lobby, 1, CONFIRM);
    let column = PerformanceRole::ALL
        .iter()
        .position(|r| *r == PerformanceRole::Vocals)
        .unwrap();
    let x = 0.53;
    let y = 0.29;
    lobby.anchors.as_mut().unwrap()[column] = [x, y];
    let row = y + 193. / 1080.;
    plug(&mut lobby, &[1]);
    assert!(lobby.pointer(x, row, 1));
    plug(&mut lobby, &[2]);
    assert!(lobby.pointer(x, row, 2));
    lobby.route(0, 0);
    assert!(lobby.microphones.slots.is_empty());
    let click = |lobby: &mut LocalLobby, offset: f32| {
        for event in [1, 2] {
            assert!(lobby.pointer(x + offset / 1920., row, event));
        }
        assert_eq!(lobby.route(0, 0), 0);
    };
    click(&mut lobby, 0.);
    assert_eq!(lobby.microphones.slots[0].id, EndpointId(2));
    assert!(!lobby.pointer(x, row + 56. / 1080., 1));
    plug(&mut lobby, &[2, 3]);
    click(&mut lobby, 145.);
    assert_eq!(lobby.microphones.slots[0].id, EndpointId(3));
    click(&mut lobby, 106.);
    assert!(lobby.microphones.slots.is_empty());
    assert!(lobby.player(0).is_none());
}

#[test]
fn ready_guitarist_can_change_and_remove_a_microphone_without_losing_ready() {
    let mut lobby = setup();
    plug(&mut lobby, &[1, 2]);
    press(&mut lobby, 1, CONFIRM);
    press(&mut lobby, 1, CONFIRM);
    lobby.observe(Observation::Lobby([Some(member(1)), None, None, None]));
    let before = *lobby.player(1).unwrap();
    assert!(before.ready);
    for button in [DOWN, CONFIRM, RIGHT] {
        assert_eq!(press(&mut lobby, 1, button), 0);
    }
    assert_eq!(lobby.microphones.slots[0].id, EndpointId(2));
    for button in [DOWN, CONFIRM, BACK] {
        assert_eq!(press(&mut lobby, 1, button), 0);
    }
    assert!(lobby.microphones.slots.is_empty());
    assert_eq!(lobby.player(1), Some(&before));
    assert_eq!(press(&mut lobby, 1, START), START);
}

#[test]
fn solo_vocalist_moves_into_the_column_and_waits_for_the_native_singing_seat() {
    for port in [0, 1] {
        let mut lobby = setup();
        plug(&mut lobby, &[3]);
        press(&mut lobby, port, CONFIRM);
        for (button, role) in [
            (LEFT, PerformanceRole::Vocals),
            (LEFT, PerformanceRole::Drums),
            (RIGHT, PerformanceRole::Vocals),
        ] {
            press(&mut lobby, port, button);
            assert_eq!(lobby.player(port).unwrap().role, role);
        }
        lobby.seat_profiles = Some([Some(Family::Strings); PORT_COUNT]);
        assert_eq!(press(&mut lobby, port, CONFIRM), 0);
        assert_eq!(
            lobby.instrument(port, Instrument::Guitar),
            Instrument::Gamepad
        );
        assert_eq!(lobby.microphones.primary(), Some(EndpointId(3)));
        lobby.seat_profiles.as_mut().unwrap()[port] = Some(Family::Vocals);
        assert_eq!(lobby.route(port, 0), 0);
        lobby.microphones.registered.push(EndpointId(3));
        assert_eq!(lobby.route(port, 0), CONFIRM);
        assert_eq!(press(&mut lobby, port, START), 0);
        let singer = Member {
            family: Family::Vocals,
            ..member(port)
        };
        lobby.observe(Observation::Lobby([None, None, Some(singer), None]));
        assert_eq!(ready_roles(&mut lobby), [false, false, true, false]);
        assert_eq!(press(&mut lobby, port, START), START);
        lobby.observe(Observation::Songs);
        assert_eq!(
            lobby.instrument(port, Instrument::Guitar),
            Instrument::Gamepad
        );
    }
}

#[test]
fn adding_a_mic_alone_joins_vocals_and_removal_revokes_ready() {
    let mut lobby = setup();
    plug(&mut lobby, &[3, 4]);
    let click = |lobby: &mut LocalLobby, offset: f32, row: f32| {
        for event in [1, 2] {
            assert!(lobby.pointer(0.59 + offset / 1920., 0.21 + row / 1080., event));
        }
        lobby.route(0, 0);
    };
    click(&mut lobby, 0., 193.);
    assert_eq!(lobby.vocal_owner(), Some(0));
    click(&mut lobby, 145., 193.);
    assert_eq!(lobby.player(0).unwrap().microphone.unwrap().endpoint, 4);
    click(&mut lobby, 106., 193.);
    assert!(lobby.microphones.slots.is_empty());
    assert!(lobby.vocal_owner().is_none());
    assert_eq!(press(&mut lobby, 0, START), 0);
}

#[test]
fn midi_can_lead_solo_vocals_after_the_mic_and_guest_seat_are_ready() {
    use crate::midi_profiles::{Assignment, Profile};
    for (assignment, toward_vocals) in [(Assignment::Guitar, LEFT), (Assignment::Drums, RIGHT)] {
        for through_device_list in [false, true] {
            let mut lobby = setup();
            let profile = Profile {
                all: assignment,
                ..Default::default()
            };
            lobby.midi_connection(2, "pads".into(), profile, 1);
            lobby.route(2, 0);
            press(&mut lobby, 2, CONFIRM);
            press(&mut lobby, 2, toward_vocals);
            assert_eq!(lobby.player(2).unwrap().role, PerformanceRole::Vocals);
            assert_eq!(press(&mut lobby, 2, CONFIRM), 0);
            assert!(lobby.vocal_owner().is_none());
            plug(&mut lobby, &[3, 4]);
            lobby.seat_profiles = Some([Some(Family::Strings); PORT_COUNT]);
            if through_device_list {
                press(&mut lobby, 2, DOWN);
            }
            assert_eq!(press(&mut lobby, 2, CONFIRM), 0);
            assert_eq!(lobby.vocal_owner(), Some(2));
            assert!(lobby.player(0).is_none());
            assert_eq!(lobby.instrument(2, Instrument::Guitar), Instrument::Gamepad);
            lobby.seat_profiles.as_mut().unwrap()[2] = Some(Family::Vocals);
            assert_eq!(lobby.route(2, 0), 0);
            lobby.microphones.registered.push(EndpointId(3));
            assert_eq!(lobby.route(2, 0), CONFIRM);
            // Before admission a fresh press may retry the join, never start.
            assert_eq!(press(&mut lobby, 2, CONFIRM), CONFIRM);
            let singer = Member {
                family: Family::Vocals,
                ..member(2)
            };
            lobby.observe(Observation::Lobby([None, None, Some(singer), None]));
            assert_eq!(press(&mut lobby, 2, CONFIRM), START);
            assert_eq!(lobby.microphones.primary(), Some(EndpointId(3)));
        }
    }
}
