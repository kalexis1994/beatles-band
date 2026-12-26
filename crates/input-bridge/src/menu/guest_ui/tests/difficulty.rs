use super::*;
use crate::menu::{Action, Menu, PointerEvent, interaction_tests::click};

fn difficulty() -> Fixture {
    let mut guest = Fixture::menu();
    guest.set(SCREEN, lobby::QUICKPLAY_DIFFICULTY);
    guest.set(SCREEN + 0x18, 0x900);
    guest.0[0x900..][..18].copy_from_slice(b"qp_seldiff_screen\0");
    guest.set(SCREEN + 0x40, 0xa00);
    guest.set(SCREEN + 0x44, 0xa10);
    for (i, address) in [0xb00, DIRECTORY, 0xc00, 0xd00].into_iter().enumerate() {
        guest.set(0xa00 + i as u32 * 4, address);
    }
    guest.set(DIRECTORY + 0x200, CAMERA);
    guest.set(TABLE, 0x940);
    guest.set(TABLE + 8, 0x960);
    guest.0[0x940..][..9].copy_from_slice(b"easy.btn\0");
    guest.0[0x960..][..9].copy_from_slice(b"hard.btn\0");
    guest
}

fn desktop(guest: &Fixture) -> Option<Layout> {
    guest.with_memory(|memory| difficulty_layout(memory, 1))
}

#[test]
fn hover_and_click_use_the_native_seat_even_during_another_players_input() {
    let mut guest = difficulty();
    let mut menu = Menu::default();
    menu.publish(desktop(&guest).unwrap());
    let point = [0.5, 0.405];
    assert!(menu.pointer_event(point, PointerEvent::Move));
    assert_eq!(
        menu.read(),
        Action::Focus {
            directory: DIRECTORY,
            component: FIRST
        }
    );
    guest.set(DIRECTORY + 0x1f4, FIRST);
    guest.set(SECOND + 0x100, 0);
    guest.set(FIRST + 0x100, 1);
    menu.publish(desktop(&guest).unwrap());
    assert_eq!(menu.read(), Action::None);
    assert!(menu.pointer_event(point, PointerEvent::Press));
    menu.controller_pressed();
    assert!(menu.pointer_event(point, PointerEvent::Release));
    assert_eq!(menu.read(), Action::Confirm);
    assert_eq!(menu.read(), Action::None);
}

#[test]
fn a_direct_click_waits_for_matching_native_focus_and_never_confirms_a_drag() {
    let mut guest = difficulty();
    let mut menu = Menu::default();
    menu.publish(desktop(&guest).unwrap());
    assert!(menu.pointer_event([0.5, 0.405], PointerEvent::Press));
    assert!(menu.pointer_event([0.5, 0.595], PointerEvent::Release));
    assert_eq!(menu.read(), Action::None);

    guest.0[0x940..][..11].copy_from_slice(b"medium.btn\0");
    guest.0[0x960..][..11].copy_from_slice(b"expert.btn\0");
    menu.publish(desktop(&guest).unwrap());
    click(&mut menu, [0.5, 0.405]);
    assert_eq!(
        menu.read(),
        Action::Focus {
            directory: DIRECTORY,
            component: FIRST
        }
    );
    assert_eq!(menu.read(), Action::None);
    guest.set(DIRECTORY + 0x1f4, FIRST);
    guest.set(SECOND + 0x100, 0);
    guest.set(FIRST + 0x100, 1);
    menu.publish(desktop(&guest).unwrap());
    assert_eq!(menu.read(), Action::Confirm);
    assert_eq!(menu.read(), Action::None);
}

#[test]
fn projection_follows_the_button_and_excludes_part_choices_and_disabled_options() {
    let mut guest = difficulty();
    guest.set(FIRST + 0xd0, 0.6f32.to_bits());
    let menu = desktop(&guest).unwrap();
    assert_eq!(menu.hit([0.5, 0.405]), None);
    assert_eq!(menu.hit([0.785, 0.405]), Some(FIRST));
    guest.set(FIRST + 0x100, 2);
    assert_eq!(desktop(&guest).unwrap().hit([0.785, 0.405]), None);
    guest.set(FIRST + 0x100, 0);
    guest.0[0x960..][..11].copy_from_slice(b"guitar.btn\0");
    assert_eq!(desktop(&guest).unwrap().hit([0.785, 0.405]), None);
    guest.0[0x940..][..9].copy_from_slice(b"bass.btn\0");
    assert!(desktop(&guest).is_none());
}

#[test]
fn stale_or_ambiguous_player_panels_cannot_confirm_pending_clicks() {
    for (address, value) in [
        (4, 1),
        (DIRECTORY + 0x170, 0x01000000),
        (DIRECTORY + 0x200, 0),
        (TABLE + 8, 0x940),
        (SECOND + 0x214, 0xb00),
        (0xa04, 0xb00),
    ] {
        let mut guest = difficulty();
        let mut menu = Menu::default();
        menu.publish(desktop(&guest).unwrap());
        click(&mut menu, [0.5, 0.595]);
        guest.set(address, value);
        assert!(desktop(&guest).is_none());
        assert!(guest.read().is_none());
        menu.publish(Layout::default());
        assert_eq!(menu.read(), Action::None);
    }
}
