use super::*;
use crate::local_lobby::PartMenu;
use crate::menu::Action;
use band_lobby::DeviceKind;
mod microphones;

fn setup() -> LocalLobby {
    let mut lobby = LocalLobby::default();
    lobby.connection(0, Some(DeviceKind::KeyboardMouse));
    lobby.connection(1, Some(DeviceKind::Gamepad));
    lobby.observe(Observation::LocalMenu);
    lobby.anchors = Some([[0.25, 0.21], [0.42, 0.21], [0.59, 0.21], [0.76, 0.21]]);
    lobby.observe(Observation::Lobby([None; 4]));
    lobby.route(0, 0);
    lobby.route(1, 0);
    lobby
}

fn ready_roles(lobby: &mut LocalLobby) -> [bool; 4] {
    lobby.take_role_feedback().map(|role| role.ready)
}

fn member(port: usize) -> Member {
    Member {
        id: [1 + port as u8; 16],
        port,
        family: Family::Strings,
        track: None,
        ready_to_load: false,
    }
}

fn press(lobby: &mut LocalLobby, port: usize, buttons: u16) -> u16 {
    let report = lobby.route(port, buttons);
    lobby.route(port, 0);
    report
}

#[test]
fn local_selector_only_plays_feedback_on_meaningful_transitions() {
    let mut lobby = setup();
    assert_eq!(lobby.take_selector_cue(), None);
    press(&mut lobby, 0, CONFIRM);
    assert_eq!(lobby.take_selector_cue(), Some(Cue::Select));
    press(&mut lobby, 0, RIGHT);
    assert_eq!(lobby.take_selector_cue(), None);
    press(&mut lobby, 0, LEFT);
    assert_eq!(lobby.take_selector_cue(), Some(Cue::Focus));
    assert!(lobby.pointer(0.25, 0.21, 0));
    assert_eq!(lobby.take_selector_cue(), Some(Cue::Focus));
    assert!(lobby.pointer(0.25, 0.21, 0));
    assert_eq!(lobby.take_selector_cue(), None);
    press(&mut lobby, 0, BACK);
    assert_eq!(lobby.take_selector_cue(), Some(Cue::Back));
    assert_eq!(press(&mut lobby, 0, BACK), BACK);
    assert_eq!(lobby.take_selector_cue(), None);
}

#[test]
fn shared_song_and_difficulty_controls_stay_with_the_leader() {
    use crate::controller_profiles::Family as ControllerFamily;
    use input_prompts::controls::Device;
    let mut lobby = setup();
    lobby.profiles.identify(1, ControllerFamily::DualSense);
    press(&mut lobby, 1, CONFIRM);
    press(&mut lobby, 0, CONFIRM);
    lobby.observe(Observation::Songs);
    assert_eq!(lobby.shared_prompts(), Some(Device::DualSense));
    lobby.observe(Observation::Parts(
        [Some(member(1)), None, None, Some(member(0))],
        [None; 4],
    ));
    assert_eq!(lobby.shared_prompts(), Some(Device::DualSense));
    lobby.observe(Observation::MainMenu);
    assert_eq!(lobby.shared_prompts(), None);
}

#[test]
fn moved_instrument_keeps_its_role_and_arrow_targets() {
    let mut lobby = setup();
    press(&mut lobby, 0, CONFIRM);
    lobby.anchors.as_mut().unwrap()[0] = [0.25, 0.55];
    assert!(!lobby.pointer(0.25, 0.21, 1));
    for event in [1, 2] {
        assert!(lobby.pointer(0.25, 0.55, event));
    }
    lobby.route(0, 0);
    assert_eq!(lobby.player(0).unwrap().role, PerformanceRole::Bass);
    for event in [1, 2] {
        assert!(lobby.pointer(0.25 + 140. / 1920., 0.55 + 190. / 1080., event));
    }
    lobby.route(0, 0);
    assert_eq!(lobby.player(0).unwrap().role, PerformanceRole::Drums);
}

#[test]
fn only_admitted_player_confirmations_pulse_the_selected_role_once() {
    let mut lobby = setup();
    let seats = [Some(member(0)), None, None, Some(member(1))];
    for port in [0, 1] {
        press(&mut lobby, port, CONFIRM);
        if port == 1 {
            for _ in 0..3 {
                press(&mut lobby, port, LEFT);
            }
        }
        press(&mut lobby, port, CONFIRM);
    }
    let pulses =
        |lobby: &mut LocalLobby| lobby.take_role_feedback().map(|role| role.just_confirmed);
    assert_eq!(pulses(&mut lobby), [false; 4]);
    lobby.observe(Observation::Lobby([Some(member(0)), None, None, None]));
    assert_eq!(pulses(&mut lobby), [false, false, false, true]);
    lobby.observe(Observation::Lobby(seats));
    assert_eq!(pulses(&mut lobby), [true, false, false, false]);
    assert_eq!(pulses(&mut lobby), [false; 4]);
    lobby.observe(Observation::Songs);
    assert_eq!(pulses(&mut lobby), [false; 4]);
    lobby.observe(Observation::Lobby(seats));
    assert_eq!(pulses(&mut lobby), [false; 4]);
    assert_eq!(ready_roles(&mut lobby), [true, false, false, true]);
    press(&mut lobby, 0, BACK);
    assert_eq!(pulses(&mut lobby), [false; 4]);
}

#[test]
fn canceled_or_disconnected_admissions_do_not_leave_a_pending_pulse() {
    for disconnect in [false, true] {
        let mut lobby = setup();
        press(&mut lobby, 0, CONFIRM);
        press(&mut lobby, 0, CONFIRM);
        assert!(lobby.controls.pending_confirmation[0].is_some());
        if disconnect {
            lobby.connection(0, None);
        } else {
            press(&mut lobby, 0, BACK);
        }
        assert_eq!(lobby.controls.pending_confirmation[0], None);
        lobby.observe(Observation::Lobby([Some(member(0)), None, None, None]));
        assert!(
            !lobby
                .take_role_feedback()
                .iter()
                .any(|role| role.just_confirmed)
        );
    }
}

#[test]
fn fourth_native_seat_lights_bass_on_the_left_and_leaves_guitar_on_the_right() {
    let mut lobby = setup();
    for port in [0, 1] {
        press(&mut lobby, port, CONFIRM);
        if port == 1 {
            for _ in 0..3 {
                press(&mut lobby, port, LEFT);
            }
        }
        press(&mut lobby, port, CONFIRM);
    }
    lobby.observe(Observation::Lobby([
        Some(member(0)),
        None,
        None,
        Some(member(1)),
    ]));
    assert_eq!(ready_roles(&mut lobby), [true, false, false, true]);
    assert_eq!(
        lobby.shared_prompts(),
        Some(input_prompts::controls::Device::Keyboard)
    );
    press(&mut lobby, 1, BACK);
    assert_eq!(ready_roles(&mut lobby), [false, false, false, true]);
}

#[test]
fn leaving_a_song_restores_only_confirmed_local_owners() {
    let returning_bassist = Member {
        track: Some(PerformanceRole::Bass),
        ready_to_load: true,
        ..member(1)
    };
    let replacement = Member {
        id: [99; 16],
        ..member(1)
    };
    for returning in [
        Some(returning_bassist),
        Some(replacement),
        Some(member(0)),
        None,
    ] {
        let mut lobby = setup();
        let seats = [Some(member(1)), None, None, None];
        press(&mut lobby, 1, CONFIRM);
        for _ in 0..3 {
            press(&mut lobby, 1, LEFT);
        }
        press(&mut lobby, 1, CONFIRM);
        lobby.observe(Observation::Lobby(seats));
        assert_eq!(press(&mut lobby, 1, START), START);
        lobby.observe(Observation::Songs);
        lobby.observe(Observation::Parts(seats, [None; 4]));
        lobby.observe(Observation::Outside);
        assert!(lobby.active().is_none());
        assert_eq!(press(&mut lobby, 1, BACK), BACK);
        lobby.observe(Observation::Transition);
        lobby.observe(Observation::Songs);
        lobby.observe(Observation::Lobby([None, None, None, returning]));
        assert!(lobby.active().is_some());
        let retained = returning == Some(returning_bassist);
        assert_eq!(
            lobby.player(1).is_some(),
            returning.is_some_and(|user| user.port == 1)
        );
        assert_eq!(ready_roles(&mut lobby), [retained, false, false, false]);
        lobby.observe(Observation::MainMenu);
        lobby.observe(Observation::Lobby(seats));
        assert!(lobby.active().is_none());
    }
}

#[test]
fn returning_from_songs_preserves_the_role_when_a_string_seat_is_reused() {
    for (port, seat, moves, column) in [(0, 0, 0, 3), (1, 3, 3, 0)] {
        let mut lobby = setup();
        let mut seats = [None; 4];
        seats[seat] = Some(member(port));
        press(&mut lobby, port, CONFIRM);
        for _ in 0..moves {
            press(&mut lobby, port, LEFT);
        }
        let expected = std::array::from_fn(|i| i == column);
        for _ in 0..2 {
            assert_eq!(press(&mut lobby, port, CONFIRM), CONFIRM);
            lobby.observe(Observation::Lobby(seats));
            assert_eq!(ready_roles(&mut lobby), expected);
            assert_eq!(press(&mut lobby, port, START), START);
            lobby.observe(Observation::Songs);
            assert_eq!(ready_roles(&mut lobby), [false; 4]);
            lobby.observe(Observation::Transition);
            lobby.observe(Observation::Lobby(seats));
            assert_eq!(ready_roles(&mut lobby), expected);
            assert_eq!(press(&mut lobby, port, BACK), BACK);
            lobby.observe(Observation::Lobby([None; 4]));
            assert_eq!(ready_roles(&mut lobby), [false; 4]);
        }
    }
}

#[test]
fn lights_follow_confirmed_roles_independently_of_join_order_and_native_seats() {
    let mut lobby = setup();
    press(&mut lobby, 1, CONFIRM);
    for _ in 0..3 {
        press(&mut lobby, 1, LEFT);
    }
    assert_eq!(ready_roles(&mut lobby), [false; 4]);
    press(&mut lobby, 1, CONFIRM);
    assert_eq!(ready_roles(&mut lobby), [false; 4]);
    let mut seats = [Some(member(1)), None, None, None];
    lobby.observe(Observation::Lobby(seats));
    assert_eq!(ready_roles(&mut lobby), [true, false, false, false]);
    press(&mut lobby, 0, CONFIRM);
    press(&mut lobby, 0, CONFIRM);
    seats[3] = Some(member(0));
    lobby.observe(Observation::Lobby(seats));
    assert_eq!(ready_roles(&mut lobby), [true, false, false, true]);
    press(&mut lobby, 1, BACK);
    seats[0] = None;
    lobby.observe(Observation::Lobby(seats));
    assert_eq!(ready_roles(&mut lobby), [false, false, false, true]);
    lobby.connection(0, None);
    assert_eq!(ready_roles(&mut lobby), [false; 4]);
}

#[test]
fn only_join_and_empty_room_back_are_available_to_an_idle_device() {
    let mut lobby = setup();
    for port in [0, 1] {
        for button in (0..16).map(|bit| 1u16 << bit) {
            if button == CONFIRM || button == START {
                continue;
            }
            assert_eq!(press(&mut lobby, port, button), button & BACK);
            assert!(lobby.model.participants().is_empty());
        }
    }
    press(&mut lobby, 0, CONFIRM);
    assert_eq!(press(&mut lobby, 1, !(CONFIRM | START)), 0);
    assert!(lobby.player(1).is_none());
    assert!(!lobby.player(0).unwrap().ready);
}

#[test]
fn held_frets_and_select_cannot_leak_through_join_or_leave() {
    let mut lobby = setup();
    let yellow = Button::Triangle as u16;
    let held = yellow | NO_FAIL;
    assert_eq!(lobby.route(1, held), 0);
    assert_eq!(lobby.route(1, held | START), 0);
    assert_eq!(lobby.route(1, held), 0);
    assert_eq!(lobby.player(1).unwrap().role, PerformanceRole::Guitar);
    assert_eq!(press(&mut lobby, 1, yellow), 0);
    assert_eq!(press(&mut lobby, 1, NO_FAIL), NO_FAIL);
    assert_eq!(press(&mut lobby, 1, yellow | CONFIRM), CONFIRM);
    lobby.observe(Observation::Lobby([Some(member(1)), None, None, None]));
    assert_eq!(press(&mut lobby, 1, yellow), 0);
    assert_eq!(press(&mut lobby, 1, yellow | BACK), BACK);
    lobby.observe(Observation::Lobby([None; 4]));
    assert_eq!(press(&mut lobby, 1, BACK), 0);
    assert_eq!(press(&mut lobby, 1, held), 0);
    lobby.observe(Observation::Songs);
    assert_eq!(press(&mut lobby, 1, held), held);
}

#[test]
fn solo_pad_can_activate_leave_and_start_without_a_desktop_player() {
    let mut lobby = setup();
    for port in [0, 1] {
        for button in [LEFT, RIGHT] {
            assert_eq!(press(&mut lobby, port, button), 0);
        }
    }
    assert_eq!(press(&mut lobby, 0, START), 0);
    assert!(lobby.model.participants().is_empty());
    for join in [START, CONFIRM] {
        assert_eq!(lobby.route(1, join), 0);
        assert_eq!(lobby.route(1, join), 0);
        assert!(!lobby.player(1).unwrap().ready);
        lobby.route(1, 0);
        assert_eq!(press(&mut lobby, 1, BACK), 0);
        assert!(lobby.model.participants().is_empty());
    }
    press(&mut lobby, 1, START);
    assert_eq!(press(&mut lobby, 1, CONFIRM), CONFIRM);
    lobby.observe(Observation::Lobby([None, None, None, Some(member(1))]));
    for (x, y) in [(0.42, 0.21), (0.59, 0.21), (0.76, 0.21)] {
        for event in 0..=2 {
            assert!(lobby.pointer(x, y, event));
            assert_eq!(lobby.route(0, 0), 0);
        }
    }
    assert!(lobby.player(0).is_none());
    assert!(lobby.controls.hover.is_none());
    assert_eq!(press(&mut lobby, 0, BACK), 0);
    assert_eq!(press(&mut lobby, 1, START), START);
}

#[test]
fn new_participant_blocks_start_until_they_confirm_or_leave() {
    let mut lobby = setup();
    press(&mut lobby, 1, CONFIRM);
    press(&mut lobby, 1, CONFIRM);
    lobby.observe(Observation::Lobby([None, None, None, Some(member(1))]));
    press(&mut lobby, 0, CONFIRM);
    assert_eq!(press(&mut lobby, 1, START), 0);
    assert_eq!(press(&mut lobby, 0, BACK), 0);
    assert_eq!(press(&mut lobby, 1, START), START);
}

#[test]
fn only_one_device_reserves_guitar_and_start_waits_for_the_native_session() {
    let mut lobby = setup();
    assert_eq!(lobby.route(0, CONFIRM), 0);
    assert_eq!(lobby.route(0, CONFIRM), 0);
    lobby.route(0, 0);
    assert!(!lobby.player(0).unwrap().ready);
    press(&mut lobby, 1, CONFIRM);
    assert_eq!(press(&mut lobby, 0, CONFIRM), CONFIRM);
    assert_eq!(press(&mut lobby, 1, CONFIRM), 0);
    assert!(!lobby.player(1).unwrap().ready);
    assert_eq!(press(&mut lobby, 0, START), 0);
    for _ in 0..3 {
        press(&mut lobby, 1, LEFT);
    }
    assert_eq!(press(&mut lobby, 1, CONFIRM), CONFIRM);
    assert_eq!(press(&mut lobby, 0, START), 0);
    let mut seats = [Some(member(0)), None, None, Some(member(1))];
    lobby.observe(Observation::Lobby(seats));
    assert_eq!(press(&mut lobby, 1, START), 0);
    lobby.observe(Observation::Unavailable);
    assert_eq!(press(&mut lobby, 0, START), 0);
    lobby.observe(Observation::Lobby(seats));
    assert_eq!(press(&mut lobby, 0, START), START);
    assert_eq!(press(&mut lobby, 1, BACK), BACK);
    assert_eq!(press(&mut lobby, 0, START), 0);
    seats[3] = None;
    lobby.observe(Observation::Lobby(seats));
    assert!(!lobby.player(1).unwrap().ready);
    assert_eq!(press(&mut lobby, 1, BACK), 0);
    assert!(lobby.player(1).is_none());
    assert_eq!(press(&mut lobby, 0, START), START);
}

#[test]
fn browsing_roles_keeps_the_native_peripheral_until_confirmation() {
    for port in [0, 1] {
        let mut lobby = setup();
        lobby.seat_profiles = Some([Some(Family::Strings); PORT_COUNT]);
        press(&mut lobby, port, CONFIRM);
        for direction in [LEFT, LEFT, LEFT, RIGHT, RIGHT, RIGHT, LEFT, LEFT] {
            assert_eq!(press(&mut lobby, port, direction), 0);
            assert_eq!(
                lobby.instrument(port, Instrument::Guitar),
                Instrument::Guitar
            );
        }
        assert_eq!(lobby.player(port).unwrap().role, PerformanceRole::Drums);
        assert_eq!(press(&mut lobby, port, CONFIRM), 0);
        assert_eq!(
            lobby.instrument(port, Instrument::Guitar),
            Instrument::Drums
        );
        assert_eq!(
            lobby.instrument(1 - port, Instrument::Guitar),
            Instrument::Guitar
        );
        assert_eq!(press(&mut lobby, port, BACK), 0);
        assert_eq!(
            lobby.instrument(port, Instrument::Guitar),
            Instrument::Guitar
        );
    }
}

#[test]
fn quick_confirmation_waits_for_the_new_native_family_and_fires_once() {
    for port in [0, 1] {
        let mut lobby = setup();
        lobby.seat_profiles = Some([Some(Family::Strings); PORT_COUNT]);
        press(&mut lobby, port, CONFIRM);
        press(&mut lobby, port, LEFT);
        press(&mut lobby, port, LEFT);
        assert_eq!(lobby.route(port, CONFIRM), 0);
        lobby.seat_profiles.as_mut().unwrap()[port] = None;
        assert_eq!(lobby.route(port, 0), 0);
        assert_eq!(lobby.route(port, START), 0);
        lobby.seat_profiles.as_mut().unwrap()[port] = Some(Family::Drums);
        assert_eq!(lobby.route(port, 0), CONFIRM);
        assert_eq!(lobby.route(port, 0), 0);

        let drums = Member {
            family: Family::Drums,
            ..member(port)
        };
        lobby.observe(Observation::Lobby([None, None, None, Some(drums)]));
        assert_eq!(ready_roles(&mut lobby), [false; 4]);
        assert_eq!(press(&mut lobby, port, START), 0);
        let seats = [None, Some(drums), None, None];
        lobby.observe(Observation::Lobby(seats));
        assert_eq!(press(&mut lobby, port, START), START);
        lobby.observe(Observation::Parts(seats, [None; 4]));
        assert_eq!(
            lobby.difficulty_columns(&seats),
            Some([None, Some(1), None, None])
        );
        assert_eq!(lobby.part_input(port, 0), None);
    }
}

#[test]
fn cancelling_a_queued_join_never_submits_it_on_a_later_poll() {
    let mut lobby = setup();
    lobby.seat_profiles = Some([Some(Family::Strings); PORT_COUNT]);
    press(&mut lobby, 1, CONFIRM);
    press(&mut lobby, 1, LEFT);
    press(&mut lobby, 1, LEFT);
    assert_eq!(press(&mut lobby, 1, CONFIRM), 0);
    assert_eq!(press(&mut lobby, 1, BACK), 0);
    lobby.seat_profiles.as_mut().unwrap()[1] = Some(Family::Drums);
    assert_eq!(lobby.route(1, 0), 0);
    assert!(!lobby.player(1).unwrap().ready);
    press(&mut lobby, 1, LEFT);
    assert_eq!(press(&mut lobby, 1, CONFIRM), 0);
    lobby.seat_profiles.as_mut().unwrap()[1] = Some(Family::Strings);
    assert_eq!(lobby.route(1, 0), CONFIRM);
    assert_eq!(lobby.route(1, 0), 0);
}

#[test]
fn drums_keep_the_second_column_without_automatic_part_input() {
    let mut lobby = setup();
    press(&mut lobby, 0, CONFIRM);
    press(&mut lobby, 0, LEFT);
    press(&mut lobby, 0, LEFT);
    press(&mut lobby, 0, CONFIRM);
    let drums = Member {
        family: Family::Drums,
        ..member(0)
    };
    let seats = [None, Some(drums), None, None];
    lobby.observe(Observation::Lobby(seats));
    assert_eq!(press(&mut lobby, 0, START), START);
    lobby.observe(Observation::Parts(seats, [None; 4]));
    assert_eq!(
        lobby.difficulty_columns(&seats),
        Some([None, Some(1), None, None])
    );
    assert_eq!(lobby.part_input(0, CONFIRM), None);
}

#[test]
fn only_the_confirmed_desktop_player_can_point_at_an_unlocked_difficulty() {
    for port in [0, 1] {
        let mut lobby = setup();
        press(&mut lobby, port, CONFIRM);
        press(&mut lobby, port, CONFIRM);
        let mut seats = [None, None, None, Some(member(port))];
        lobby.observe(Observation::Lobby(seats));
        assert_eq!(press(&mut lobby, port, START), START);
        assert_eq!(lobby.desktop_difficulty_seat(&seats), None);
        seats[3].as_mut().unwrap().track = Some(PerformanceRole::Guitar);
        assert_eq!(
            lobby.desktop_difficulty_seat(&seats),
            (port == 0).then_some(3)
        );
        seats[3].as_mut().unwrap().ready_to_load = true;
        assert_eq!(lobby.desktop_difficulty_seat(&seats), None);
        seats[3].as_mut().unwrap().ready_to_load = false;
        seats[3].as_mut().unwrap().id = [42; 16];
        assert_eq!(lobby.desktop_difficulty_seat(&seats), None);
    }
}

#[test]
fn difficulty_preserves_the_lineup_through_admission_and_manual_part_changes() {
    use PerformanceRole::*;
    let mut lobby = setup();
    press(&mut lobby, 1, CONFIRM);
    press(&mut lobby, 1, CONFIRM);
    press(&mut lobby, 0, CONFIRM);
    for _ in 0..3 {
        press(&mut lobby, 0, LEFT);
    }
    press(&mut lobby, 0, CONFIRM);
    let mut seats = [Some(member(0)), None, None, Some(member(1))];
    lobby.observe(Observation::Lobby(seats));
    assert_eq!(lobby.difficulty_columns(&seats), None);
    assert_eq!(press(&mut lobby, 1, START), START);
    let expected = Some([Some(0), None, None, Some(3)]);
    assert_eq!(lobby.difficulty_columns(&seats), expected);
    lobby.anchors = None;
    assert_eq!(
        lobby.difficulty_anchors(&seats),
        Some([Some(0.25), None, None, Some(0.76)])
    );
    seats[0].as_mut().unwrap().track = Some(Bass);
    seats[3].as_mut().unwrap().track = Some(Guitar);
    lobby.observe(Observation::Parts(seats, [None; 4]));
    assert_eq!(lobby.part_input(0, 0), None);
    assert_eq!(lobby.part_input(1, 0), None);
    assert_eq!(lobby.difficulty_columns(&seats), expected);
    assert_eq!(lobby.desktop_difficulty_seat(&seats), Some(0));
    let styles = [
        Some(input_prompts::controls::Device::Keyboard),
        None,
        None,
        None,
    ];
    assert_eq!(lobby.style_devices(&seats), styles);
    seats[3].as_mut().unwrap().track = Some(Bass);
    assert_eq!(lobby.difficulty_columns(&seats), None);
    assert_eq!(lobby.style_devices(&seats), [None; 4]);
    seats[0].as_mut().unwrap().track = Some(Guitar);
    assert_eq!(lobby.style_devices(&seats), styles);
    assert_eq!(lobby.desktop_difficulty_seat(&seats), Some(0));
    assert_eq!(
        lobby.difficulty_columns(&seats),
        Some([Some(3), None, None, Some(0)])
    );
    seats[0].as_mut().unwrap().id = [42; 16];
    assert_eq!(lobby.difficulty_columns(&seats), None);
    assert_eq!(lobby.style_devices(&seats), [None; 4]);
}

#[test]
fn part_choice_waits_for_native_focus_and_never_confirms_difficulty() {
    let mut lobby = setup();
    press(&mut lobby, 0, CONFIRM);
    for _ in 0..3 {
        press(&mut lobby, 0, LEFT);
    }
    press(&mut lobby, 0, CONFIRM);
    let mut seats = [None, None, None, Some(member(0))];
    lobby.observe(Observation::Lobby(seats));
    assert_eq!(press(&mut lobby, 0, START), START);
    lobby.observe(Observation::Songs);
    let mut menu = PartMenu {
        directory: 12,
        guitar: 20,
        bass: 30,
        focus: 20,
    };
    lobby.observe(Observation::Parts(seats, [None, None, None, Some(menu)]));
    assert_eq!(
        lobby.part_input(0, 0),
        Some((
            0,
            Action::Focus {
                directory: 12,
                component: 30
            }
        ))
    );
    menu.focus = 30;
    lobby.observe(Observation::Parts(seats, [None, None, None, Some(menu)]));
    assert_eq!(lobby.part_input(0, 0), Some((CONFIRM, Action::None)));
    assert_eq!(lobby.part_input(0, 0), None);
    seats[3].as_mut().unwrap().track = Some(PerformanceRole::Bass);
    lobby.observe(Observation::Parts(seats, [None; 4]));
    assert_eq!(lobby.part_input(0, 0), None);
    assert_eq!(lobby.route(0, CONFIRM), CONFIRM);
}

#[test]
fn pointer_selection_matches_the_drawn_column_and_requires_release_inside() {
    let mut lobby = setup();
    press(&mut lobby, 0, CONFIRM);
    let drums = 0.42;
    let bass = 0.25;
    lobby.pointer(drums, 0.21, 1);
    lobby.pointer(bass, 0.21, 2);
    lobby.route(0, 0);
    assert_eq!(lobby.player(0).unwrap().role, PerformanceRole::Guitar);
    for report in [0, CONFIRM] {
        assert!(lobby.pointer(drums, 0.21, 1));
        assert!(lobby.pointer(drums, 0.21, 2));
        assert_eq!(lobby.route(0, 0), report);
    }
    assert_eq!(lobby.instrument(0, Instrument::Guitar), Instrument::Drums);
    lobby.observe(Observation::Lobby([Some(member(0)), None, None, None]));
    assert_eq!(press(&mut lobby, 0, START), 0);
    let drums = Member {
        family: Family::Drums,
        ..member(0)
    };
    lobby.observe(Observation::Lobby([None, Some(drums), None, None]));
    assert_eq!(press(&mut lobby, 0, START), START);
    lobby.observe(Observation::Songs);
    lobby.observe(Observation::Outside);
    assert_eq!(lobby.instrument(0, Instrument::Guitar), Instrument::Drums);
    lobby.observe(Observation::MainMenu);
    assert_eq!(lobby.instrument(0, Instrument::Guitar), Instrument::Guitar);
}

#[test]
fn pointer_capture_survives_leave_but_not_capture_loss() {
    let mut lobby = setup();
    press(&mut lobby, 0, CONFIRM);
    let guitar = 0.76;
    for event in [4, 3] {
        lobby.pointer(guitar, 0.21, 1);
        lobby.pointer(0., 0., event);
        lobby.pointer(guitar, 0.21, 2);
        assert_eq!(lobby.route(0, 0), if event == 3 { CONFIRM } else { 0 });
        assert_eq!(lobby.player(0).unwrap().ready, event == 3);
    }
    lobby.observe(Observation::Lobby([Some(member(0)), None, None, None]));
    lobby.help_bar_center_y = Some(0.84);
    for event in [1, 2] {
        lobby.pointer(1588. / 1920., 0.89, event);
    }
    assert_eq!(lobby.route(0, 0), 0);
    lobby.help_bar_center_y = Some(0.89);
    lobby.pointer(1588. / 1920., 0.89, 1);
    lobby.pointer(1588. / 1920., 0.89, 2);
    assert_eq!(lobby.route(0, 0), START);
}

#[test]
fn no_microphone_no_vocal_reservation_and_other_screens_keep_controls() {
    let mut lobby = setup();
    press(&mut lobby, 0, CONFIRM);
    press(&mut lobby, 0, LEFT);
    assert_eq!(lobby.player(0).unwrap().role, PerformanceRole::Vocals);
    assert_eq!(lobby.controls.mic_focus[0], None);
    assert_eq!(press(&mut lobby, 0, CONFIRM), 0);
    assert!(!lobby.player(0).unwrap().ready);
    assert_eq!(press(&mut lobby, 0, BACK), 0);
    assert_eq!(press(&mut lobby, 0, BACK), BACK);
    lobby.observe(Observation::Outside);
    lobby.observe(Observation::Lobby([None; 4]));
    assert_eq!(press(&mut lobby, 0, CONFIRM | START), CONFIRM | START);
}

#[test]
fn midi_ports_join_confirm_and_leave_independently_of_the_desktop() {
    use crate::midi_profiles::{Assignment, Profile};
    let mut lobby = setup();
    let kit = Profile {
        all: Assignment::Drums,
        ..Default::default()
    };
    let bass = Profile {
        all: Assignment::Bass,
        ..Default::default()
    };
    lobby.midi_connection(2, "kit".into(), kit, 1);
    lobby.midi_connection(3, "bass".into(), bass, 2);
    for port in [2, 3] {
        lobby.route(port, 0);
        assert!(lobby.player(port).is_none());
        press(&mut lobby, port, START);
        assert!(!lobby.player(port).unwrap().ready);
        press(&mut lobby, port, CONFIRM);
        assert!(lobby.player(port).unwrap().ready);
    }
    assert!(lobby.player(0).is_none());
    press(&mut lobby, 0, CONFIRM);
    assert_eq!(lobby.player(0).unwrap().role, PerformanceRole::Guitar);
    assert_eq!(lobby.player(2).unwrap().role, PerformanceRole::Drums);
    assert_eq!(lobby.player(3).unwrap().role, PerformanceRole::Bass);
    lobby.midi_connection(2, "kit".into(), kit, 1);
    assert!(lobby.player(2).unwrap().ready);
    lobby.midi_connection(2, "other".into(), kit, 4);
    assert!(lobby.player(2).is_none());
    assert!(lobby.player(3).unwrap().ready);
    lobby.connection(3, None);
    assert!(lobby.player(3).is_none());
    assert!(lobby.player(0).is_some());
}

#[test]
fn a_kit_without_start_needs_separate_hits_to_join_ready_and_continue() {
    use crate::midi_profiles::{Assignment, Profile};
    let mut lobby = setup();
    let profile = Profile {
        all: Assignment::Drums,
        ..Default::default()
    };
    lobby.midi_connection(2, "kit".into(), profile, 3);
    lobby.route(2, 0);
    assert_eq!(press(&mut lobby, 2, CONFIRM), 0);
    assert!(!lobby.player(2).unwrap().ready);
    lobby.route(2, CONFIRM);
    assert!(lobby.player(2).unwrap().ready);
    let drummer = Member {
        family: Family::Drums,
        ..member(2)
    };
    lobby.observe(Observation::Lobby([None, Some(drummer), None, None]));
    assert_eq!(lobby.route(2, CONFIRM), 0);
    lobby.route(2, 0);
    assert_eq!(press(&mut lobby, 2, CONFIRM), START);
}

#[test]
fn a_joined_gamepad_uses_the_assigned_green_and_red_buttons_and_preserves_the_dpad() {
    use crate::instrument_bindings::InstrumentKeys;
    let mut lobby = setup();
    lobby.profiles.connect(1, 4, "pad");
    assert!(
        lobby
            .profiles
            .edit(1)
            .unwrap()
            .assign(InstrumentKeys::Strings, 0, BACK)
    );
    let mut gesture = crate::instrument_menu::MenuPress::default();
    assert!(lobby.physical_menu(1).is_none());
    let join = gesture.translate(CONFIRM, lobby.physical_menu(1), true);
    lobby.route(1, join);
    let menu = lobby.physical_menu(1).unwrap();
    assert_eq!(gesture.translate(CONFIRM, Some(menu), true), CONFIRM);
    gesture.translate(0, Some(menu), true);
    assert_eq!(gesture.translate(CONFIRM, Some(menu), true), BACK);
    assert_eq!(menu.buttons(BACK | LEFT, true), CONFIRM | LEFT);
    assert_eq!(menu.buttons(CONFIRM, false), BACK);
    let icon = menu.hint(input_prompts::controls::Button::Cross).unwrap();
    assert_eq!(
        icon,
        crate::instrument_menu::pad_code(lobby.profiles.prompts(1), BACK)
    );
}
