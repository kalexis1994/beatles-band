use super::*;
use input_prompts::controls::Button;
use layout::Target;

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
        rows,
        selected,
        ..Layout::default()
    }
}

#[test]
fn click_waits_for_guest_focus_without_any_draw_calls() {
    let mut menu = Menu::default();
    menu.publish(layout(1, 0));
    let hit = menu.shown.hit([0.5, 0.64]);
    menu.pointer.event(hit, 1);
    menu.pointer.event(hit, 2);
    assert_eq!(menu.read(), Button::Down as u16);
    for _ in 0..3 {
        menu.publish(layout(1, 0));
        assert_eq!(menu.read(), 0);
    }
    menu.publish(layout(1, 1));
    assert_eq!(menu.read(), 0);
    assert_eq!(menu.read(), Button::Cross as u16);
    assert_eq!(menu.read(), 0);
}

#[test]
fn popup_blocks_background_and_cancels_click_even_if_it_reuses_an_address() {
    let mut menu = Menu::default();
    menu.publish(layout(1, 0));
    menu.pointer.event(Some(10), 1);
    menu.pointer.event(Some(10), 2);
    let mut popup = layout(2, 0);
    popup.rows.truncate(1);
    popup.rows[0].bounds = Bounds::between([0.4, 0.3], [0.6, 0.35]);
    menu.publish(popup);
    assert_eq!(menu.shown.hit([0.5, 0.57]), None);
    assert_eq!(menu.shown.hit([0.5, 0.33]), Some(10));
    assert_eq!(menu.read(), 0);
}

#[test]
fn stale_snapshot_cannot_confirm_and_lost_focus_invalidates_hits() {
    let mut menu = Menu::default();
    menu.publish(layout(1, 0));
    menu.pointer.event(Some(10), 1);
    menu.pointer.event(Some(10), 2);
    menu.published = Some(Instant::now() - Duration::from_secs(1));
    assert_eq!(menu.read(), 0);
    menu.publish(Layout::default());
    assert_eq!(menu.shown.hit([0.5, 0.57]), None);
    menu.publish(layout(1, 0));
    assert_eq!(menu.read(), 0);
}
