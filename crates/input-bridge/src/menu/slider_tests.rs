use super::{
    interaction_tests::{click, layout},
    slider::Slider,
    *,
};

fn audio(selected: u32, current: u32) -> Layout {
    let mut screen = layout(1, 0);
    screen.selected = selected;
    screen.sliders = vec![Slider {
        row: 11,
        component: 80,
        start: 0.65,
        end: 0.87,
        center_y: 0.64,
        half_height: 0.02,
        current,
        last: 11,
    }];
    screen
}

#[test]
fn quick_seek_focuses_the_bound_row_and_commits_once_after_feedback() {
    let mut menu = Menu::default();
    menu.publish(audio(10, 4));
    click(&mut menu, [0.69, 0.64]);
    assert_eq!(
        menu.read(),
        Action::Focus {
            directory: 123,
            component: 11
        }
    );
    for (selected, current, expected) in [
        (11, 4, Action::Confirm),
        (80, 4, Action::None),
        (80, 4, Action::StepLeft),
        (80, 3, Action::None),
        (80, 3, Action::StepLeft),
        (80, 2, Action::None),
        (80, 2, Action::Confirm),
        (11, 2, Action::None),
    ] {
        menu.publish(audio(selected, current));
        assert_eq!(menu.read(), expected);
    }
}

#[test]
fn captured_handle_keeps_its_offset_and_can_reverse_outside_the_window() {
    let mut menu = Menu::default();
    menu.publish(audio(80, 10));
    assert!(menu.pointer_event([0.858, 0.64], PointerEvent::Press));
    menu.pointer_event([0.864, 0.56], PointerEvent::Move);
    assert_eq!(menu.read(), Action::None);
    menu.pointer_event([1.2, 0.56], PointerEvent::Move);
    assert_eq!(menu.read(), Action::StepRight);
    menu.pointer_event([0., 0.], PointerEvent::Leave);
    menu.publish(audio(80, 11));
    assert_eq!(menu.read(), Action::None);
    menu.pointer_event([-0.1, 0.56], PointerEvent::Move);
    assert_eq!(menu.pointer.hovered, Some(11));
    assert_eq!(menu.read(), Action::StepLeft);
    menu.pointer_event([0.858, 0.56], PointerEvent::Release);
    menu.publish(audio(80, 10));
    assert_eq!(menu.read(), Action::None);
    menu.publish(audio(80, 10));
    assert_eq!(menu.read(), Action::Confirm);
}

#[test]
fn editing_blocks_hover_navigation_and_stops_on_stale_feedback() {
    let mut menu = Menu::default();
    menu.publish(audio(80, 4));
    assert!(!menu.pointer_event([0.5, 0.56], PointerEvent::Move));
    assert_eq!(menu.read(), Action::None);
    click(&mut menu, [0.87, 0.64]);
    assert_eq!(menu.read(), Action::StepRight);
    menu.publish(audio(80, 4));
    assert_eq!(menu.read(), Action::None);
    assert!(menu.sliders.row().is_none());
    for change in [0, 1, 2, 3] {
        menu.publish(audio(80, 4));
        menu.pointer_event([0.65, 0.64], PointerEvent::Press);
        let mut next = audio(80, 4);
        match change {
            0 => next.screen = 2,
            1 => next.sliders.clear(),
            2 => next.sliders[0].component = 81,
            _ => menu.cancel(),
        }
        menu.publish(next);
        assert_eq!(menu.read(), Action::None);
        assert!(menu.sliders.row().is_none());
    }
}

#[test]
fn second_channel_waits_for_the_first_editor_to_close() {
    let snapshot = |selected, current| {
        let mut screen = audio(selected, current);
        screen.sliders.push(Slider {
            row: 10,
            component: 81,
            center_y: 0.57,
            current: 4,
            ..screen.sliders[0]
        });
        screen
    };
    let mut menu = Menu::default();
    menu.publish(snapshot(11, 4));
    click(&mut menu, [0.71, 0.64]);
    assert_eq!(menu.read(), Action::Confirm);
    menu.publish(snapshot(80, 4));
    assert_eq!(menu.read(), Action::None);
    click(&mut menu, [0.75, 0.57]);
    for (selected, current, expected) in [
        (80, 4, Action::StepLeft),
        (80, 3, Action::None),
        (80, 3, Action::Confirm),
        (11, 3, Action::None),
        (
            11,
            3,
            Action::Focus {
                directory: 123,
                component: 10,
            },
        ),
        (10, 3, Action::Confirm),
        (81, 3, Action::None),
        (81, 3, Action::StepRight),
    ] {
        menu.publish(snapshot(selected, current));
        assert_eq!(menu.read(), expected);
    }
}
