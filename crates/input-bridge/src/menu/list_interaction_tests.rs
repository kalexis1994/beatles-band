use super::{
    interaction_tests::{click, layout},
    *,
};

fn list(selected: usize, provider: u32) -> Layout {
    Layout {
        prompts: vec![layout::Target {
            id: 800,
            action: Some(input_prompts::controls::Button::Cross),
            bounds: Bounds::between([0.8, 0.9], [0.95, 0.95]),
            scale: [1., 1.],
            anchor: [0., 0., 0.],
        }],
        list: Some(layout::ListWindow {
            component: 101,
            provider,
            first: 10,
            destination: 10,
            count: 40,
            slots: 2,
        }),
        ..layout(1, selected)
    }
}

#[test]
fn list_navigation_dispatches_scroll_and_activates_the_list() {
    let mut menu = Menu::default();
    menu.publish(list(0, 900));
    click(&mut menu, [0.5, 0.64]);
    assert_eq!(
        menu.read(),
        Action::Scroll {
            component: 101,
            delta: 1
        }
    );
    menu.publish(list(1, 900));
    assert_eq!(menu.read(), Action::None);
    menu.publish(list(1, 900));
    assert_eq!(menu.read(), Action::Confirm);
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
    assert!(matches!(menu.read(), Action::Scroll { .. }));
    menu.publish(list(1, 901));
    assert_eq!(menu.read(), Action::None);
}

#[test]
fn only_the_requested_logical_item_can_follow_a_recenter() {
    for (selected, expected) in [(11, Action::Confirm), (12, Action::None)] {
        let mut menu = Menu::default();
        menu.publish(list(0, 900));
        click(&mut menu, [0.5, 0.64]);
        assert_eq!(
            menu.read(),
            Action::Scroll {
                component: 101,
                delta: 1
            }
        );
        for _ in 0..2 {
            let mut shifted = list(0, 900);
            shifted.list.as_mut().unwrap().first = 11;
            shifted.list.as_mut().unwrap().destination = 11;
            shifted.rows[0].id = 11;
            shifted.rows[1].id = 12;
            shifted.selected = selected;
            menu.publish(shifted);
        }
        assert_eq!(menu.read(), expected);
        assert_eq!(menu.read(), Action::None);
    }
}

fn scrolling() -> Layout {
    let mut moving = list(1, 900);
    moving.rows.clear();
    moving.list.as_mut().unwrap().destination = 11;
    moving
}

fn pending_selection() -> Menu {
    let mut menu = Menu::default();
    menu.publish(list(0, 900));
    click(&mut menu, [0.5, 0.64]);
    assert_eq!(
        menu.read(),
        Action::Scroll {
            component: 101,
            delta: 1
        }
    );
    menu.publish(scrolling());
    menu
}

fn settled() -> Layout {
    let mut next = list(1, 900);
    let window = next.list.as_mut().unwrap();
    window.first = 11;
    window.destination = 11;
    next.rows.remove(0);
    next
}

#[test]
fn activation_waits_for_a_stable_window_and_is_delivered_once() {
    let mut menu = pending_selection();
    for _ in 0..4 {
        assert_eq!(menu.read(), Action::None);
        menu.publish(scrolling());
    }
    menu.publish(settled());
    assert_eq!(menu.read(), Action::None);
    menu.publish(settled());
    assert_eq!(menu.read(), Action::Confirm);
    assert_eq!(menu.read(), Action::None);
}

#[test]
fn new_click_or_stalled_scroll_cancels_deferred_activation() {
    let mut menu = pending_selection();
    assert!(!menu.pointer_event([0.5, 0.64], PointerEvent::Press));
    menu.publish(settled());
    assert_eq!(menu.read(), Action::None);

    let mut menu = pending_selection();
    menu.published = Some(Instant::now() - Duration::from_secs(1));
    menu.publish(scrolling());
    menu.publish(settled());
    assert_eq!(menu.read(), Action::None);
}

#[test]
fn upward_hover_notifies_the_list_without_confirming() {
    let mut menu = Menu::default();
    menu.publish(list(1, 900));
    menu.pointer_event([0.5, 0.57], PointerEvent::Move);
    assert_eq!(
        menu.read(),
        Action::Scroll {
            component: 101,
            delta: -1
        }
    );
    menu.publish(list(0, 900));
    assert_eq!(menu.read(), Action::None);
}

#[test]
fn read_only_row_updates_details_without_activating_an_empty_panel() {
    let mut menu = Menu::default();
    menu.publish(list(0, 900));
    click(&mut menu, [0.5, 0.64]);
    assert_eq!(
        menu.read(),
        Action::Scroll {
            component: 101,
            delta: 1
        }
    );
    menu.publish(list(1, 900));
    assert_eq!(menu.read(), Action::None);
    let mut read_only = list(1, 900);
    read_only.prompts.clear();
    menu.publish(read_only);
    assert_eq!(menu.read(), Action::None);
    click(&mut menu, [0.5, 0.64]);
    assert_eq!(menu.read(), Action::None);
}

#[test]
fn wheel_only_reaches_the_scrollable_list_under_the_cursor() {
    let mut input = crate::Input::default();
    input.menu.publish(layout(1, 0));
    input.wheel([0.5, 0.56], -120);
    assert_eq!(input.menu.read(), Action::None);
    assert_eq!(input.controls.read(0), 0);
    input.menu.publish(list(0, 100));
    input.wheel([0.9, 0.92], -120);
    assert_eq!(input.menu.read(), Action::None);
    input.wheel([0.5, 0.56], -60);
    assert_eq!(input.menu.read(), Action::None);
    input.wheel([0.5, 0.56], -180);
    assert_eq!(
        input.menu.read(),
        Action::Scroll {
            component: 101,
            delta: 2
        }
    );
    assert_eq!(input.menu.read(), Action::None);
    assert_eq!(input.controls.read(0), 0);
    let mut short = list(0, 100);
    short.list.as_mut().unwrap().slots = 40;
    input.menu.publish(short);
    input.wheel([0.5, 0.56], 120);
    assert_eq!(input.menu.read(), Action::None);
}

#[test]
fn changing_native_lists_discards_unconsumed_wheel_input() {
    let mut input = crate::Input::default();
    input.menu.publish(list(0, 100));
    input.wheel([0.5, 0.56], -120);
    input.menu.publish(list(0, 101));
    assert_eq!(input.menu.read(), Action::None);
}

#[test]
fn song_wheel_moves_the_window_from_any_focus_slot_and_stops_at_the_edges() {
    let mut input = crate::Input::default();
    let song_list = |first, slot| {
        let mut layout = list(0, 100);
        let window = layout.list.as_mut().unwrap();
        window.slots = 9;
        window.first = first;
        window.destination = first;
        layout.selected = first + slot;
        let top = 0.4 + first as f32 * 0.01;
        layout.song_bar = scroll::ScrollBar::from_thumb(0.5, 0.8, top, top + 0.09, *window, 1, 7);
        layout
    };
    for (first, slot, ticks, new_first, selected) in [
        (10, 2, -1, 13, 14),
        (10, 6, -1, 13, 16),
        (10, 6, 1, 7, 14),
        (10, 3, -2, 16, 17),
        (30, 5, -2, 31, 35),
        (1, 4, 2, 0, 5),
    ] {
        input.menu.publish(song_list(first, slot));
        input.wheel([0.4, 0.55], ticks * 120);
        assert_eq!(
            input.menu.read(),
            Action::SetListWindow {
                component: 101,
                first: new_first,
                selected,
            }
        );
        assert_eq!(input.menu.read(), Action::None);
        assert_eq!(input.controls.read(0), 0);
    }
    for (first, ticks) in [(0, 1), (31, -1)] {
        input.menu.publish(song_list(first, 4));
        input.wheel([0.4, 0.55], ticks * 120);
        assert_eq!(input.menu.read(), Action::None);
    }
}

#[test]
fn song_highlight_tracks_only_the_current_thumb_and_persists_during_a_drag() {
    let mut input = crate::Input::default();
    let songs = |x, top| {
        let mut layout = list(0, 100);
        layout.song_bar =
            scroll::ScrollBar::from_thumb(0.5, x, top, top + 0.02, layout.list.unwrap(), 0, 1);
        layout
    };
    input.menu.publish(songs(0.8, 0.5));
    assert!(input.bar_event([0.8, 0.6], &PointerEvent::Move));
    assert!(input.menu.song_thumb_highlight().is_none());
    assert!(input.bar_event([0.8, 0.51], &PointerEvent::Move));
    let original = input.menu.song_thumb_highlight().unwrap();
    assert_eq!(input.menu.read(), Action::None);
    input.menu.publish(songs(0.8, 0.55));
    assert!(input.menu.song_thumb_highlight().is_none());
    assert!(input.bar_event([0.8, 0.56], &PointerEvent::Press));
    input.menu.publish(songs(0.7, 0.55));
    assert!(input.bar_event([0.2, 0.51], &PointerEvent::Move));
    assert_ne!(input.menu.song_thumb_highlight().unwrap(), original);
    assert!(input.bar_event([0.2, 0.51], &PointerEvent::Release));
    assert!(input.menu.song_thumb_highlight().is_none());
    assert!(input.bar_event([0.7, 0.56], &PointerEvent::Move));
    input.bar_event([0., 0.], &PointerEvent::Leave);
    assert!(input.menu.song_thumb_highlight().is_none());
}

#[test]
fn song_wheel_survives_recycling_and_drag_ends_when_the_provider_changes() {
    let mut input = crate::Input::default();
    let song_list = |provider, position| {
        let mut layout = list(0, provider);
        layout.selected = position;
        let window = layout.list.as_mut().unwrap();
        window.destination = position;
        layout.song_bar = scroll::ScrollBar::from_thumb(0.5, 0.8, 0.5, 0.52, *window, 0, 1);
        layout
    };
    input.menu.publish(song_list(1, 10));
    input.wheel([0.72, 0.51], -60);
    input.menu.publish(song_list(1, 11));
    input.wheel([0.72, 0.51], -60);
    assert_eq!(input.menu.read(), Action::None);
    input.menu.publish(song_list(1, 10));
    assert_eq!(
        input.menu.read(),
        Action::SetListWindow {
            component: 101,
            first: 13,
            selected: 13,
        }
    );
    assert!(input.bar_event([0.8, 0.51], &PointerEvent::Press));
    input.menu.publish(song_list(2, 10));
    assert!(!input.bar_event([0.4, 0.7], &PointerEvent::Release));
    assert_eq!(input.menu.read(), Action::None);
}
