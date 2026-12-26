use super::*;

use layout::Target;

fn click(menu: &mut Menu, point: [f32; 2]) {
    assert!(menu.pointer_event(point, PointerEvent::Press));
    assert!(menu.pointer_event(point, PointerEvent::Release));
}

fn layout(screen: u32, selected: usize) -> Layout {
    let rows = [0.55, 0.62]
        .into_iter()
        .enumerate()
        .map(|(index, y)| Target {
            id: 10 + index as u32,
            bounds: Bounds::between([0.4, y], [0.6, y + 0.04]),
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

fn list(selected: usize, provider: u32) -> Layout {
    Layout {
        list: Some(layout::ListWindow {
            component: 101,
            provider,
            first: 10,
            count: 40,
        }),
        ..layout(1, selected)
    }
}

#[test]
fn list_focus_uses_absolute_index_and_activation_uses_the_list() {
    let mut menu = Menu::default();
    menu.publish(list(0, 900));
    click(&mut menu, [0.5, 0.64]);
    assert_eq!(
        menu.read(),
        Action::SelectRow {
            component: 101,
            index: 11
        }
    );
    menu.publish(list(1, 900));
    assert_eq!(
        menu.read(),
        Action::Activate {
            component: 101,
            player: 25
        }
    );
    assert_eq!(menu.read(), Action::None);
    assert_eq!(
        menu.scroll(-1),
        Some(Action::Scroll {
            component: 101,
            delta: -1
        })
    );
    menu.publish(layout(1, 0));
    assert_eq!(menu.scroll(1), None);
}

#[test]
fn changing_the_provider_cancels_a_click_even_when_indices_match() {
    let mut menu = Menu::default();
    menu.publish(list(0, 900));
    click(&mut menu, [0.5, 0.64]);
    assert!(matches!(menu.read(), Action::SelectRow { .. }));
    menu.publish(list(1, 901));
    assert_eq!(menu.read(), Action::None);
}

#[test]
fn only_the_requested_logical_item_can_follow_a_recenter() {
    for (selected, expected) in [
        (
            11,
            Action::Activate {
                component: 101,
                player: 25,
            },
        ),
        (12, Action::None),
    ] {
        let mut menu = Menu::default();
        menu.publish(list(0, 900));
        click(&mut menu, [0.5, 0.64]);
        assert_eq!(
            menu.read(),
            Action::SelectRow {
                component: 101,
                index: 11
            }
        );
        let mut shifted = list(0, 900);
        shifted.list.as_mut().unwrap().first = 11;
        shifted.rows[0].id = 11;
        shifted.rows[1].id = 12;
        shifted.selected = selected;
        menu.publish(shifted);
        assert_eq!(menu.read(), expected);
        assert_eq!(menu.read(), Action::None);
    }
}
