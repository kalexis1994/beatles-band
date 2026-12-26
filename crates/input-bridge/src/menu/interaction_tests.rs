use super::*;
use input_prompts::controls::Button;
use layout::Bounds;

#[test]
fn presentation_without_labels_preserves_style_but_cannot_confirm_a_click() {
    let mut menu = Menu::default();
    let row = Label {
        id: 5,
        role: Role::Row(true),
        bounds: Bounds::between([0.4, 0.4], [0.6, 0.45]),
    };
    menu.position = Some([0.5, 0.42]);
    menu.label(row);
    menu.publish();
    menu.pointer.event(Some(5), 1);
    menu.pointer.event(Some(5), 2);
    menu.publish();
    assert_eq!(menu.read(), 0);
    assert_eq!(menu.label(row), HoverStyle::Highlight);
    menu.publish();
    assert_eq!(menu.read(), Button::Cross as u16);
    menu.published = Some(Instant::now() - Duration::from_secs(1));
    menu.publish();
    assert!(menu.shown.rows.is_empty());
}

#[test]
fn hover_is_steady_and_navigation_restores_animation() {
    let mut menu = Menu::default();
    let row = Label {
        id: 12,
        role: Role::Row(true),
        bounds: Bounds::between([0.3, 0.4], [0.7, 0.44]),
    };
    assert_eq!(menu.label(row), HoverStyle::Original);
    menu.publish();
    menu.position = Some([0.5, 0.42]);
    for _ in 0..3 {
        menu.label(row);
        menu.publish();
        assert_eq!(menu.label(row), HoverStyle::Highlight);
        menu.building.clear();
    }
    menu.position = Some([0.1, 0.1]);
    menu.label(row);
    menu.publish();
    assert_eq!(menu.label(row), HoverStyle::Idle);
    menu.cancel();
    assert_eq!(menu.label(row), HoverStyle::Original);
}

#[test]
fn a_fast_click_survives_the_colour_transition_but_never_confirms_early() {
    let mut menu = Menu::default();
    let first = Label {
        id: 11,
        role: Role::Row(true),
        bounds: Bounds::between([0.25, 0.45], [0.75, 0.49]),
    };
    let second = Label {
        id: 12,
        role: Role::Row(false),
        bounds: Bounds::between([0.3, 0.5], [0.7, 0.54]),
    };
    menu.label(first);
    menu.label(second);
    menu.publish();
    menu.position = Some([0.5, 0.52]);
    menu.pointer.event(Some(12), 1);
    menu.pointer.event(Some(12), 2);
    assert_eq!(menu.read(), Button::Down as u16);
    let old = Label {
        role: Role::Row(false),
        ..first
    };
    for _ in 0..4 {
        assert_eq!(menu.label(old), HoverStyle::Idle);
        assert_eq!(menu.label(second), HoverStyle::Highlight);
        menu.publish();
        assert_eq!(menu.read(), 0);
    }
    menu.label(old);
    menu.label(Label {
        role: Role::Row(true),
        ..second
    });
    menu.publish();
    assert_eq!(menu.read(), 0);
    assert_eq!(menu.read(), Button::Cross as u16);
    assert_eq!(menu.read(), 0);
}

#[test]
fn repeated_draws_keep_the_latest_focus_and_modal_dialog_blocks_scene_hits() {
    let mut menu = Menu::default();
    let first = Label {
        id: 1,
        role: Role::SceneRow(true),
        bounds: Bounds::between([0.4, 0.65], [0.6, 0.68]),
    };
    let second = Label {
        id: 2,
        role: Role::SceneRow(false),
        bounds: Bounds::between([0.4, 0.69], [0.6, 0.72]),
    };
    menu.position = Some([0.5, 0.70]);
    menu.label(first);
    menu.label(second);
    menu.publish();
    assert_eq!(menu.read(), Button::Down as u16);
    for _ in 0..2 {
        assert_eq!(
            menu.label(Label {
                role: Role::SceneRow(false),
                ..first
            }),
            HoverStyle::Idle
        );
        assert_eq!(
            menu.label(Label {
                role: Role::SceneRow(true),
                ..second
            }),
            HoverStyle::Highlight
        );
    }
    menu.publish();
    assert_eq!(menu.shown.rows.len(), 2);
    assert_eq!(menu.shown.selected, 1);
    menu.pointer.event(Some(2), 1);
    menu.label(first);
    menu.label(second);
    menu.label(Label {
        id: 3,
        role: Role::Row(true),
        bounds: Bounds::between([0.4, 0.4], [0.6, 0.45]),
    });
    menu.publish();
    assert_eq!(menu.shown.hit([0.5, 0.70]), None);
    assert_eq!(menu.shown.hit([0.5, 0.42]), Some(3));
    menu.pointer.event(Some(3), 2);
    assert_eq!(menu.read(), 0);
}

#[test]
fn back_caption_on_the_right_of_the_icon_is_clickable() {
    let layout = Layout::collect(&[
        Label {
            id: 1,
            role: Role::Prompt(Button::Circle),
            bounds: Bounds::between([0.098, 0.898], [0.116, 0.931]),
        },
        Label {
            id: 2,
            role: Role::Caption,
            bounds: Bounds::between([0.119, 0.897], [0.153, 0.933]),
        },
    ]);
    assert_eq!(layout.hit([0.14, 0.91]), Some(2));
    assert_eq!(layout.hit([0.1, 0.91]), Some(2));
    assert!(matches!(layout.prompt(2), Some(Button::Circle)));
}

#[test]
fn footer_uses_the_caption_and_neighbouring_button() {
    let mut menu = Menu::default();
    let caption = Label {
        id: 2,
        role: Role::Caption,
        bounds: Bounds::between([0.77, 0.9], [0.87, 0.93]),
    };
    menu.label(caption);
    menu.label(Label {
        id: 3,
        role: Role::Prompt(Button::Cross),
        bounds: Bounds::between([0.88, 0.9], [0.9, 0.93]),
    });
    menu.publish();
    let hit = menu.shown.hit([0.8, 0.91]);
    assert_eq!(hit, Some(2));
    assert_eq!(menu.shown.hit([0.89, 0.91]), hit);
    menu.pointer.event(hit, 1);
    menu.pointer.event(hit, 2);
    assert_eq!(menu.read(), Button::Cross as u16);
    assert_eq!(menu.read(), 0);
}
