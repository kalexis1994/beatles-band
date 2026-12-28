use super::*;

use layout::Target;

#[test]
fn stick_navigation_follows_the_active_screen_and_connected_device() {
    use band_lobby::DeviceKind;
    use layout::ScreenKind;
    let mut input = crate::Input::default();
    input.lobby.connection(1, Some(DeviceKind::Gamepad));
    input.lobby.connection(2, Some(DeviceKind::Guitar));
    for kind in [
        ScreenKind::Menu,
        ScreenKind::Difficulty,
        ScreenKind::Gameplay,
        ScreenKind::Pause,
    ] {
        input.menu.publish(Layout {
            kind,
            ..Layout::default()
        });
        assert_eq!(input.uses_menu_stick(1), kind != ScreenKind::Gameplay);
        assert!(!input.uses_menu_stick(2));
    }
    input.pad_capture = Some((1, crate::instrument_bindings::InstrumentKeys::Strings, 0));
    assert!(!input.uses_menu_stick(1));
    input.pad_capture = None;
    input.lobby.connection(1, None);
    assert!(!input.uses_menu_stick(1));
}

pub(super) fn click(menu: &mut Menu, point: [f32; 2]) {
    assert!(menu.pointer_event(point, PointerEvent::Press));
    assert!(menu.pointer_event(point, PointerEvent::Release));
}

pub(super) fn layout(screen: u32, selected: usize) -> Layout {
    let rows = [0.55, 0.62]
        .into_iter()
        .enumerate()
        .map(|(index, y)| Target {
            id: 10 + index as u32,
            bounds: Bounds::between([0.4, y], [0.6, y + 0.04]),
            scale: [1., 1.],
            anchor: [0., 0., y],
            action: None,
        })
        .collect();
    Layout {
        screen,
        directory: 123,
        player: Some(25),
        rows,
        selected: 10 + selected as u32,
        ..Layout::default()
    }
}

#[test]
fn click_waits_for_guest_focus_without_any_draw_calls() {
    let mut menu = Menu::default();
    menu.publish(layout(1, 0));
    click(&mut menu, [0.5, 0.64]);
    assert_eq!(
        menu.read(),
        Action::Focus {
            directory: 123,
            component: 11
        }
    );
    assert_eq!(menu.read(), Action::None);
    menu.publish(layout(1, 1));
    assert_eq!(
        menu.read(),
        Action::Activate {
            component: 11,
            player: 25
        }
    );
    assert_eq!(menu.read(), Action::None);
}

#[test]
fn popup_blocks_background_and_cancels_click_even_if_it_reuses_an_address() {
    let mut menu = Menu::default();
    menu.publish(layout(1, 0));
    click(&mut menu, [0.5, 0.57]);
    let mut popup = layout(2, 0);
    popup.rows.truncate(1);
    popup.rows[0].bounds = Bounds::between([0.4, 0.3], [0.6, 0.35]);
    menu.publish(popup);
    assert_eq!(menu.shown.hit([0.5, 0.57]), None);
    assert_eq!(menu.shown.hit([0.5, 0.33]), Some(10));
    assert_eq!(menu.read(), Action::None);
}

#[test]
fn stale_snapshot_cannot_confirm_and_lost_focus_invalidates_hits() {
    let mut menu = Menu::default();
    menu.publish(layout(1, 0));
    click(&mut menu, [0.5, 0.57]);
    menu.published = Some(Instant::now() - Duration::from_secs(1));
    assert_eq!(menu.read(), Action::None);
    menu.publish(Layout::default());
    assert_eq!(menu.shown.hit([0.5, 0.57]), None);
    menu.publish(layout(1, 0));
    assert_eq!(menu.read(), Action::None);
}

#[test]
fn rejected_focus_does_not_retry_until_the_pointer_moves() {
    let mut menu = Menu::default();
    menu.publish(layout(1, 0));
    click(&mut menu, [0.5, 0.64]);
    assert!(matches!(menu.read(), Action::Focus { .. }));
    for _ in 0..3 {
        menu.publish(layout(1, 0));
        assert_eq!(menu.read(), Action::None);
    }
    menu.pointer_event([0.5, 0.64], PointerEvent::Move);
    assert!(matches!(menu.read(), Action::Focus { .. }));
    menu.publish(layout(1, 1));
    assert_eq!(menu.read(), Action::None);
}

#[test]
fn leaving_cancels_a_press_but_preserves_a_completed_click_once() {
    let mut menu = Menu::default();
    menu.publish(layout(1, 0));
    let point = [0.5, 0.57];
    menu.pointer_event(point, PointerEvent::Press);
    menu.pointer_event(point, PointerEvent::Leave);
    menu.pointer_event(point, PointerEvent::Release);
    assert_eq!(menu.read(), Action::None);
    click(&mut menu, point);
    menu.pointer_event(point, PointerEvent::Leave);
    assert_eq!(
        menu.read(),
        Action::Activate {
            component: 10,
            player: 25
        }
    );
    assert_eq!(menu.read(), Action::None);
}

fn grid(selected: u32) -> Layout {
    let mut panel = layout(1, 0);
    panel.selected = selected;
    panel.rows = [10, 11, 12, 13]
        .into_iter()
        .map(|id| {
            let x = if id % 2 == 0 { 0.25 } else { 0.65 };
            let y = if id < 12 { 0.35 } else { 0.55 };
            Target {
                id,
                bounds: Bounds::between([x, y], [x + 0.1, y + 0.04]),
                scale: [1., 1.],
                anchor: [x, 0., y],
                action: None,
            }
        })
        .collect();
    panel
}

#[test]
fn diagonal_grid_click_focuses_only_the_destination() {
    let mut menu = Menu::default();
    menu.publish(grid(10));
    assert!(!menu.pointer_event([0.5, 0.47], PointerEvent::Move));
    assert_eq!(menu.read(), Action::None);
    click(&mut menu, [0.7, 0.57]);
    assert_eq!(
        menu.read(),
        Action::Focus {
            directory: 123,
            component: 13
        }
    );
    menu.publish(grid(13));
    assert_eq!(
        menu.read(),
        Action::Activate {
            component: 13,
            player: 25
        }
    );
    assert_eq!(menu.read(), Action::None);
}

#[test]
fn crossing_columns_while_pressed_never_activates_the_release_target() {
    let mut menu = Menu::default();
    menu.publish(grid(10));
    menu.pointer_event([0.3, 0.37], PointerEvent::Press);
    menu.pointer_event([0.7, 0.37], PointerEvent::Release);
    assert_eq!(
        menu.read(),
        Action::Focus {
            directory: 123,
            component: 11
        }
    );
    menu.publish(grid(11));
    assert_eq!(menu.read(), Action::None);
}

fn with_confirm(selected: usize) -> Layout {
    let mut panel = layout(1, selected);
    panel.prompts.push(Target {
        id: 20,
        bounds: Bounds::between([0.8, 0.9], [0.95, 0.95]),
        anchor: [0., 0., 0.9],
        scale: [1., 1.],
        action: Some(input_prompts::controls::Button::Cross),
    });
    panel
}

#[test]
fn rapid_hover_keeps_focus_while_footer_actions_refresh() {
    let mut menu = Menu::default();
    menu.publish(with_confirm(0));
    for index in [1, 0, 1, 0, 1] {
        let point = [0.5, if index == 0 { 0.57 } else { 0.64 }];
        menu.pointer_event(point, PointerEvent::Move);
        let target = 10 + index as u32;
        assert_eq!(
            menu.read(),
            Action::Focus {
                directory: 123,
                component: target
            }
        );
        for panel in [layout(1, index), with_confirm(index)] {
            menu.publish(panel);
            assert_eq!(menu.position, Some(point));
            assert_eq!(menu.pointer.hovered, Some(target));
            assert_eq!(menu.read(), Action::None);
        }
    }
}

#[test]
fn footer_changes_preserve_a_row_click_but_cancel_disappearing_actions() {
    let mut menu = Menu::default();
    menu.publish(with_confirm(0));
    click(&mut menu, [0.5, 0.64]);
    assert!(matches!(menu.read(), Action::Focus { .. }));
    menu.publish(layout(1, 1));
    assert_eq!(
        menu.read(),
        Action::Activate {
            component: 11,
            player: 25
        }
    );

    let footer = [0.87, 0.92];
    menu.publish(with_confirm(1));
    click(&mut menu, footer);
    menu.publish(layout(1, 1));
    menu.publish(with_confirm(1));
    assert_eq!(menu.read(), Action::None);

    menu.pointer_event(footer, PointerEvent::Press);
    let mut changed = with_confirm(1);
    changed.prompts[0].action = Some(input_prompts::controls::Button::Circle);
    menu.publish(changed);
    menu.pointer_event(footer, PointerEvent::Release);
    assert_eq!(menu.read(), Action::None);
}

#[test]
fn pause_routes_a_click_through_the_pausing_players_confirm_action() {
    let mut menu = Menu::default();
    let pause = |selected| Layout {
        kind: layout::ScreenKind::Pause,
        player: None,
        ..layout(2, selected)
    };
    menu.publish(pause(0));
    click(&mut menu, [0.5, 0.64]);
    assert!(matches!(menu.read(), Action::Focus { component: 11, .. }));
    menu.publish(pause(1));
    assert_eq!(menu.read(), Action::Confirm);
    assert_eq!(menu.read(), Action::None);
}
