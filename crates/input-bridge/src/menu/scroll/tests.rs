use super::*;
use crate::{
    binding_grid::Row,
    menu::layout::Layout,
    settings_art::{SettingsArt, TabStrip},
};

fn grid(first: usize, scale: f32) -> Grid {
    let project = |x: f32| (scale * x).round() as i32;
    Grid {
        action_left: project(415.),
        track_x: project(1432.),
        bar_hot: false,
        midi: true,
        first,
        total: 21,
        columns: [project(1014.), project(1310.)],
        rows: std::array::from_fn(|i| Row {
            y: project(375. + i as f32 * 35.),
            ..Default::default()
        }),
        focus: None,
        listening: false,
        cancel_anchor: None,
        gamepad: None,
    }
}

fn editor() -> Input {
    let mut input = Input::default();
    input.menu.publish(Layout {
        kind: ScreenKind::ControlSettings,
        ..Default::default()
    });
    input.settings_art = Some(SettingsArt {
        tabs: TabStrip {
            edges: std::array::from_fn(|i| {
                300 + (1300 * i / crate::settings_art::TAB_COUNT) as i32
            }),
            y: 210,
            height: 50,
            active: 2,
            focus: None,
            controllers: None,
        },
        #[cfg(windows)]
        fret: None,
        midi: Default::default(),
        grid: Some(grid(0, 1.)),
    });
    input
}

#[test]
fn a_binding_window_only_consumes_ticks_over_the_actions_or_track() {
    let mut input = editor();
    input.wheel([0.5, 0.2], 120);
    input.wheel([0.08, 0.45], -240);
    input.wheel([0.45, 0.7], 120);
    assert_eq!(input.binding_scroll.take(0, 13), None);
    input.wheel([0.5, 0.45], -60);
    assert_eq!(input.binding_scroll.take(0, 13), None);
    input.wheel([0.5, 0.45], -60);
    assert_eq!(input.binding_scroll.take(0, 13), Some(1));
    input.wheel([1432. / 1920., 0.47], -120);
    assert_eq!(input.binding_scroll.take(1, 13), Some(2));
    input.keyboard.listening = Some((
        crate::instrument_bindings::InstrumentKeys::Strings,
        0,
        Default::default(),
    ));
    input.wheel([0.5, 0.45], 120);
    assert_eq!(input.binding_scroll.take(2, 13), None);
}

#[test]
fn dragging_keeps_the_grab_offset_across_resize_and_releases_outside_the_track() {
    let mut input = editor();
    let bar = grid(0, 1.).bar().unwrap();
    let point = [
        bar.x / 1920.,
        (bar.thumb_top + 0.8 * bar.thumb_height) / 1080.,
    ];
    assert!(input.bar_event(point, &PointerEvent::Press));
    assert!(input.bar_event(point, &PointerEvent::Move));
    assert_eq!(input.binding_scroll.take(0, 13), Some(0));
    input.settings_art.as_mut().unwrap().grid = Some(grid(0, 0.8));
    let bar = grid(0, 0.8).bar().unwrap();
    let y = bar.y + 6. * (bar.length - bar.thumb_height) / 13. + 0.8 * bar.thumb_height;
    assert!(input.bar_event([0.1, y / 1080.], &PointerEvent::Move));
    assert_eq!(input.binding_scroll.take(0, 13), Some(6));
    assert!(input.bar_event([0., 0.], &PointerEvent::Leave));
    assert!(input.bar_event([1., 1.], &PointerEvent::Release));
    assert_eq!(input.binding_scroll.take(6, 13), Some(13));
    assert!(!input.bar_event([0.5, 0.4], &PointerEvent::Move));
    assert!(input.binding_scroll.grab.is_none());
    assert_eq!(input.menu.read(), super::super::Action::None);
}

#[test]
fn track_click_and_return_to_top_use_the_drawn_extent() {
    let mut scroll = BindingScroll::default();
    let bar = grid(0, 1.).bar().unwrap();
    assert!(scroll.pointer(&bar, [bar.x, bar.y + bar.length], &PointerEvent::Press));
    assert_eq!(scroll.take(0, 13), Some(13));
    assert!(scroll.pointer(&bar, [bar.x, bar.y], &PointerEvent::Release));
    assert_eq!(scroll.take(13, 13), Some(0));
    let mut short = grid(0, 1.);
    short.total = VISIBLE;
    assert!(short.bar().is_none());
}
