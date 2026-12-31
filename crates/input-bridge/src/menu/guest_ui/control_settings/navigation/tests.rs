use super::*;
use crate::controller_profiles::Family;
use band_lobby::DeviceKind;
use input_prompts::controls::Device;
mod midi;

#[test]
fn game_options_toggle_once_per_press_and_return_focus_to_native_list() {
    let mut nav = Navigation::default();
    let mut input = Input::default();
    let rows = GameOption::ALL.map(Item::Game);
    for buttons in [
        Button::Down as u16,
        0,
        Button::Cross as u16,
        Button::Cross as u16,
        0,
    ] {
        assert!(nav.route(&mut input, 0, buttons, true, &rows));
    }
    assert!(input.game_settings.enabled(GameOption::SkipIntro));
    assert!(!nav.in_settings());
    assert_eq!(nav.selected, Some(rows[0]));
    for button in [Button::Down, Button::Cross] {
        for buttons in [button as u16, button as u16, 0] {
            assert!(nav.route(&mut input, 0, buttons, true, &rows));
        }
    }
    assert!(input.game_settings.enabled(GameOption::GuitarEffects));
    assert!(input.game_settings.enabled(GameOption::SkipIntro));
    assert_eq!(nav.selected, Some(rows[1]));
    assert!(!nav.in_settings());
    let page = super::super::page::compose(
        &input,
        &nav,
        rows.map(|item| (item, String::new())).to_vec(),
    );
    assert_eq!(page[1].row, page[0].row + 1.);
    assert!(page[1].focused && !page[0].focused);
    assert!(nav.route(&mut input, 0, Button::Up as u16, true, &rows));
    assert_eq!(nav.selected, Some(rows[0]));
    assert!(nav.route(&mut input, 0, 0, true, &rows));
    assert!(nav.route(&mut input, 0, Button::Up as u16, true, &rows));
    assert!(nav.selected.is_none());
}

#[test]
fn vulkan_only_offers_supported_settings_and_shortcuts_preserve_an_open_draft() {
    use crate::display::Control;
    let mut input = Input::default();
    input.display.available = true;
    input.display.vulkan_max_anisotropy = Some(8);
    let mut nav = Navigation::default();
    nav.focus(&mut input, Some(Item::Display));
    nav.activate(&mut input);
    let graphics = Item::OutputTab(OutputTab::Graphics);
    let display = Item::OutputTab(OutputTab::Display);
    let filter = Item::Output(Control::Anisotropy);
    let apply = Item::Output(Control::Apply);
    assert_eq!(nav.selected, Some(filter));
    assert!(
        nav.rows(&input)
            .iter()
            .map(|row| row.0)
            .eq([graphics, display, filter, apply])
    );
    tap(&mut nav, &mut input, Button::Up);
    assert_eq!(nav.selected, Some(graphics));
    tap(&mut nav, &mut input, Button::RightBumper);
    let expected = [
        graphics,
        display,
        Item::Output(Control::FrameLimit),
        Item::Output(Control::ShowPerformance),
        apply,
    ];
    assert!(nav.rows(&input).iter().map(|row| row.0).eq(expected));
    assert_eq!(nav.selected, Some(display));
    tap(&mut nav, &mut input, Button::Down);
    assert_eq!(nav.selected, Some(expected[2]));
    tap(&mut nav, &mut input, Button::Cross);
    tap(&mut nav, &mut input, Button::Right);
    assert_eq!(nav.output.frame_limit.fps(), Some(30));
    nav.sync_panel(true);
    tap(&mut nav, &mut input, Button::Circle);
    assert!(nav.output.frame_limit.fps().is_none());
    assert!(nav.output.show_performance);
    tap(&mut nav, &mut input, Button::Down);
    tap(&mut nav, &mut input, Button::Cross);
    nav.sync_panel(true);
    assert!(!nav.output.show_performance);
}

#[test]
fn unsupported_vulkan_filter_never_focuses_an_invisible_tab() {
    let mut input = Input::default();
    input.display.available = true;
    input.display.vulkan_max_anisotropy = Some(0);
    let mut nav = Navigation::default();
    nav.focus(&mut input, Some(Item::Display));
    nav.activate(&mut input);
    for button in [Button::Up, Button::LeftBumper, Button::RightBumper] {
        tap(&mut nav, &mut input, button);
        assert_eq!(
            nav.selected,
            Some(Item::Output(crate::display::Control::FrameLimit))
        );
    }
}

#[test]
fn vulkan_filter_respects_device_limits_and_applies_across_tabs() {
    use crate::display::{Anisotropy, SceneQuality};
    let mut input = Input::default();
    input.display.available = true;
    input.display.vulkan_max_anisotropy = Some(8);
    input.display.current.scene_quality = SceneQuality::Classic;
    let mut nav = Navigation::default();
    nav.focus(&mut input, Some(Item::Display));
    nav.activate(&mut input);
    for (button, expected) in [
        (Button::Right, Anisotropy::X8),
        (Button::Right, Anisotropy::Native),
        (Button::Left, Anisotropy::X8),
    ] {
        tap(&mut nav, &mut input, button);
        assert_eq!(nav.output.scene_quality.filters().anisotropy, expected);
    }
    assert_eq!(input.display.current.scene_quality, SceneQuality::Classic);
    tap(&mut nav, &mut input, Button::RightBumper);
    for _ in 0..3 {
        tap(&mut nav, &mut input, Button::Down);
    }
    tap(&mut nav, &mut input, Button::Cross);
    assert_eq!(input.display.pending, Some(nav.output));
}

#[cfg(windows)]
#[test]
fn updates_open_from_the_last_options_row_with_or_without_display_settings() {
    for available in [false, true] {
        let mut input = Input::default();
        input.display.available = available;
        let mut nav = Navigation::default();
        for _ in nav.rows(&input) {
            tap(&mut nav, &mut input, Button::Down);
        }
        assert_eq!(nav.selected, Some(Item::Updates));
        tap(&mut nav, &mut input, Button::Up);
        assert_eq!(nav.selected, Some(Item::Audio));
        tap(&mut nav, &mut input, Button::Down);
        tap(&mut nav, &mut input, Button::Cross);
        assert!(input.updates.view().is_some());
    }
}

#[test]
fn display_page_is_host_gated_and_discards_unapplied_edits() {
    let mut input = Input::default();
    let mut nav = Navigation::default();
    assert!(!nav.rows(&input).iter().any(|(id, _)| *id == Item::Display));
    input.display.available = true;
    tap(&mut nav, &mut input, Button::Down);
    tap(&mut nav, &mut input, Button::Down);
    assert_eq!(nav.selected, Some(Item::Display));
    tap(&mut nav, &mut input, Button::Cross);
    assert_eq!(nav.output_tab, OutputTab::Graphics);
    tap(&mut nav, &mut input, Button::Up);
    tap(&mut nav, &mut input, Button::Right);
    tap(&mut nav, &mut input, Button::Down);
    tap(&mut nav, &mut input, Button::Right);
    assert!(!nav.output.fullscreen);
    tap(&mut nav, &mut input, Button::Circle);
    assert!(input.display.pending.is_none());
    assert_eq!(nav.selected, Some(Item::Display));
    tap(&mut nav, &mut input, Button::Cross);
    assert!(nav.output.fullscreen);
    tap(&mut nav, &mut input, Button::RightBumper);
    tap(&mut nav, &mut input, Button::Down);
    tap(&mut nav, &mut input, Button::Cross);
    tap(&mut nav, &mut input, Button::Left);
    tap(&mut nav, &mut input, Button::Down);
    assert!(!nav.output.fullscreen);
    assert!(nav.editing_output.is_some());
    tap(&mut nav, &mut input, Button::Circle);
    assert!(nav.output.fullscreen);
    assert!(nav.in_display());
    tap(&mut nav, &mut input, Button::Down);
    tap(&mut nav, &mut input, Button::Cross);
    tap(&mut nav, &mut input, Button::Left);
    tap(&mut nav, &mut input, Button::Cross);
    tap(&mut nav, &mut input, Button::LeftBumper);
    tap(&mut nav, &mut input, Button::Down);
    assert_eq!(
        nav.selected,
        Some(Item::Output(crate::display::Control::SceneQuality))
    );
    tap(&mut nav, &mut input, Button::Left);
    assert_eq!(
        nav.output.scene_quality,
        crate::display::SceneQuality::Balanced
    );
    tap(&mut nav, &mut input, Button::RightBumper);
    for _ in 0..5 {
        tap(&mut nav, &mut input, Button::Down);
    }
    assert_eq!(
        nav.selected,
        Some(Item::Output(crate::display::Control::FrameLimit))
    );
    tap(&mut nav, &mut input, Button::Cross);
    tap(&mut nav, &mut input, Button::Left);
    tap(&mut nav, &mut input, Button::Cross);
    assert_eq!(nav.output.frame_limit.fps(), Some(120));
    assert!(input.display.current.frame_limit.fps().is_none());
    tap(&mut nav, &mut input, Button::Down);
    tap(&mut nav, &mut input, Button::Cross);
    assert!(nav.output.show_performance && nav.output.vsync);
    assert!(!input.display.current.show_performance);
    tap(&mut nav, &mut input, Button::Down);
    tap(&mut nav, &mut input, Button::Cross);
    assert_eq!(input.display.pending.unwrap().frame_limit.fps(), Some(120));
    assert!(input.display.pending.unwrap().show_performance);
    assert_eq!(
        input.display.pending.unwrap().scene_quality,
        crate::display::SceneQuality::Balanced
    );
    assert_eq!(
        input.display.pending.unwrap().resolution.size(),
        [1600, 900]
    );
}

#[test]
fn tab_hover_does_not_switch_pages_and_apply_commits_both_drafts() {
    use crate::display::{Control, SceneQuality};
    let mut input = Input::default();
    let mut nav = Navigation::default();
    nav.focus(&mut input, Some(Item::Display));
    nav.activate(&mut input);
    tap(&mut nav, &mut input, Button::Down);
    assert_eq!(nav.selected, Some(Item::Output(Control::AntiAliasing)));
    tap(&mut nav, &mut input, Button::Right);
    let changed = nav.output;
    assert!(matches!(changed.scene_quality, SceneQuality::Custom(_)));
    nav.focus(&mut input, Some(Item::OutputTab(OutputTab::Display)));
    assert_eq!(nav.output_tab, OutputTab::Graphics);
    assert!(
        nav.rows(&input)
            .iter()
            .any(|(item, _)| *item == Item::Output(Control::AntiAliasing))
    );
    nav.activate(&mut input);
    assert_eq!(nav.output_tab, OutputTab::Display);
    tap(&mut nav, &mut input, Button::Down);
    tap(&mut nav, &mut input, Button::Right);
    tap(&mut nav, &mut input, Button::LeftBumper);
    assert!(!nav.output.fullscreen);
    assert_eq!(nav.output.scene_quality, changed.scene_quality);
    assert!(input.display.pending.is_none());
    nav.focus(&mut input, Some(Item::Output(Control::Apply)));
    nav.activate(&mut input);
    assert_eq!(input.display.pending, Some(nav.output));
    assert_eq!(input.display.current, crate::display::Settings::default());
}

#[test]
fn internal_resolution_is_independent_and_requires_a_saved_restart() {
    use crate::display::{Control, SceneResolution};
    let mut input = Input::default();
    let mut nav = Navigation::default();
    nav.focus(&mut input, Some(Item::Display));
    nav.activate(&mut input);
    let scene = Item::Output(Control::SceneResolution);
    let apply = Item::Output(Control::Apply);
    let label = |nav: &Navigation, input: &Input| {
        nav.rows(input)
            .into_iter()
            .find(|(item, _)| *item == apply)
            .unwrap()
            .1
    };
    nav.focus(&mut input, Some(scene));
    tap(&mut nav, &mut input, Button::Right);
    assert_eq!(nav.output.scene_resolution, SceneResolution::Qhd);
    assert_eq!(nav.output.resolution, input.display.current.resolution);
    assert_eq!(label(&nav, &input), input.labels.pc_save_restart.as_ref());
    assert!(input.display.pending.is_none());
    nav.focus(&mut input, Some(apply));
    nav.activate(&mut input);
    let saved = input.display.pending.take().unwrap();
    input.display.current = serde_json::from_slice(&serde_json::to_vec(&saved).unwrap()).unwrap();
    input.display.saved = true;
    assert_eq!(
        label(&nav, &input),
        input.labels.pc_restart_pending.as_ref()
    );
    input.display.active_scene_resolution = saved.scene_resolution;
    assert_eq!(label(&nav, &input), input.labels.pc_display_saved.as_ref());
    input.display.scene_resolution_locked = true;
    assert!(!nav.rows(&input).iter().any(|(item, _)| *item == scene));
}

pub(super) fn tap(nav: &mut Navigation, input: &mut Input, button: Button) {
    let items: Vec<_> = nav.rows(input).into_iter().map(|row| row.0).collect();
    nav.route(input, 1, button as u16, true, &items);
    nav.route(input, 1, 0, true, &items);
}

#[test]
fn editor_follows_hotplug_without_an_intermediate_controller_list() {
    let mut input = Input::default();
    let mut nav = Navigation::default();
    nav.open(Tab::Desktop);
    tap(&mut nav, &mut input, Button::Right);
    assert_eq!(nav.tab, Tab::Gamepad);
    assert_eq!(nav.rows(&input).len(), TABS.len());
    for port in [2, 1, 3] {
        input.lobby.connection(port, Some(DeviceKind::Gamepad));
        input.lobby.profiles.connect(port, port as u32, "test");
        input.lobby.profiles.identify(2, Family::DualSense);
        nav.validate_device(&mut input);
        assert_eq!(nav.editing_port(), Some(2));
        if port == 2 {
            assert!(matches!(nav.rows(&input)[TABS.len()].0, Item::Key(..)));
            tap(&mut nav, &mut input, Button::Down);
            assert_eq!(nav.selected, Some(Item::Key(InstrumentKeys::Strings, 0)));
            tap(&mut nav, &mut input, Button::Up);
        }
    }
    let rows = nav.rows(&input);
    for (port, detected) in [(1, "XBOX"), (2, "PLAYSTATION"), (3, "XBOX")] {
        assert_eq!(rows[port + TABS.len() - 1].0, Item::Gamepad(port));
        assert_eq!(rows[port + TABS.len() - 1].1, format!("{detected} {port}"));
    }
    tap(&mut nav, &mut input, Button::Down);
    assert_eq!(nav.selected, Some(Item::Gamepad(2)));
    assert_eq!(input.lobby.profiles.prompts(2), Device::DualSense);
    tap(&mut nav, &mut input, Button::Right);
    assert_eq!(nav.editing_port(), Some(3));
    nav.focus(&mut input, Some(Item::Gamepad(1)));
    assert_eq!(nav.editing_port(), Some(3));
    nav.activate(&mut input);
    assert_eq!(nav.editing_port(), Some(1));
    tap(&mut nav, &mut input, Button::Down);
    assert_eq!(nav.selected, Some(Item::Key(InstrumentKeys::Strings, 0)));
    tap(&mut nav, &mut input, Button::Up);
    assert_eq!(nav.selected, Some(Item::Gamepad(1)));
    input.lobby.connection(1, None);
    input.lobby.connection(3, None);
    nav.validate_device(&mut input);
    assert_eq!(nav.editing_port(), Some(2));
    assert!(matches!(nav.rows(&input)[TABS.len()].0, Item::Key(..)));
    input.lobby.connection(2, None);
    nav.validate_device(&mut input);
    assert_eq!(nav.rows(&input).len(), TABS.len());
    assert!(nav.back(&mut input));
    assert_eq!(nav.selected, Some(Item::Controls));
}

#[test]
fn scrolling_skips_controller_subtabs_and_keeps_capture_on_the_selected_port() {
    let mut input = Input::default();
    for port in [1, 3] {
        input.lobby.connection(port, Some(DeviceKind::Gamepad));
        input
            .lobby
            .profiles
            .connect(port, port as u32, "same model");
    }
    let mut nav = Navigation::default();
    nav.focus(&mut input, Some(Item::Tab(Tab::Gamepad)));
    nav.activate(&mut input);
    let items: Vec<_> = nav.rows(&input).into_iter().map(|row| row.0).collect();
    tap(&mut nav, &mut input, Button::Down);
    tap(&mut nav, &mut input, Button::Right);
    input.binding_scroll.wheel = -1200;
    nav.scroll(&mut input, &items);
    assert_eq!(nav.first, 5);
    tap(&mut nav, &mut input, Button::Down);
    assert_eq!(nav.selected, Some(Item::Key(InstrumentKeys::Strings, 5)));
    nav.activate(&mut input);
    assert_eq!(input.pad_capture, Some((3, InstrumentKeys::Strings, 5)));
    input.lobby.connection(1, None);
    nav.validate_device(&mut input);
    assert_eq!(input.pad_capture, Some((3, InstrumentKeys::Strings, 5)));
    input.lobby.connection(3, None);
    nav.validate_device(&mut input);
    assert_eq!(input.pad_capture, None);
    assert_eq!(nav.first, 0);
    assert!(!input.controls_changed);
}

#[test]
fn capture_is_owned_by_one_instance_and_cannot_escape_into_navigation() {
    let mut input = Input::default();
    for port in 1..=2 {
        input.lobby.connection(port, Some(DeviceKind::Gamepad));
        input
            .lobby
            .profiles
            .connect(port, port as u32, "same model");
    }
    let mut nav = Navigation::default();
    nav.open(Tab::Gamepad);
    nav.focus(&mut input, Some(Item::Gamepad(2)));
    nav.activate(&mut input);
    assert_eq!(nav.editing_port(), Some(2));
    tap(&mut nav, &mut input, Button::Down);
    let items: Vec<_> = nav.rows(&input).into_iter().map(|row| row.0).collect();
    let cross = Button::Cross as u16;
    let circle = Button::Circle as u16;
    for _ in 0..3 {
        assert!(nav.route(&mut input, 2, cross, false, &items));
    }
    nav.route(&mut input, 2, 0, false, &items);
    tap(&mut nav, &mut input, Button::Circle);
    assert!(input.key(65, true));
    assert!(input.pad_capture.is_some());
    assert!(!input.controls_changed);
    assert!(nav.route(&mut input, 2, circle, false, &items));
    nav.route(&mut input, 2, 0, false, &items);
    assert!(input.pad_capture.is_none());
    assert_eq!(input.gameplay_buttons(2, circle), cross);
    assert_eq!(input.gameplay_buttons(1, circle), circle);
    assert_eq!(nav.editing_port(), Some(2));
    nav.activate(&mut input);
    nav.route(&mut input, 2, Button::Start as u16, false, &items);
    assert!(input.pad_capture.is_none());
    nav.activate(&mut input);
    input.lobby.profiles.connect(2, 3, "replacement");
    nav.validate_device(&mut input);
    assert!(input.pad_capture.is_none());
    assert_eq!(nav.editing_port(), Some(1));
    assert_eq!(nav.selected, Some(Item::Tab(Tab::Gamepad)));
    assert_eq!(input.gameplay_buttons(2, circle), circle);
}

#[test]
fn cancelling_capture_keeps_the_existing_binding_and_the_same_cell() {
    let mut nav = Navigation::default();
    let mut input = Input::default();
    nav.open(Tab::Desktop);
    tap(&mut nav, &mut input, Button::Down);
    tap(&mut nav, &mut input, Button::Right);
    tap(&mut nav, &mut input, Button::Cross);
    assert_eq!(
        input.keyboard.listening,
        Some((InstrumentKeys::Strings, 0, Column::Alternate))
    );
    tap(&mut nav, &mut input, Button::RightBumper);
    assert!(input.key(27, true));
    input.key(27, false);
    assert_eq!(input.keyboard.listening, None);
    assert_eq!(input.keyboard.keys(InstrumentKeys::Strings)[0], [112, 86]);
    assert_eq!(nav.selected, Some(Item::Key(InstrumentKeys::Strings, 0)));
    assert_eq!(nav.column, Column::Alternate);
    assert_eq!(nav.tab, Tab::Desktop);
    assert!(!input.controls_changed);
    assert_eq!(input.controls.read(0), 0);
}

#[test]
fn both_instruments_share_one_list_and_keep_independent_alternates() {
    let mut nav = Navigation::default();
    let mut input = Input::default();
    nav.open(Tab::Desktop);
    let items: Vec<_> = nav.rows(&input).into_iter().map(|row| row.0).collect();
    for _ in 0..9 {
        tap(&mut nav, &mut input, Button::Down);
        nav.scroll(&mut input, &items);
    }
    assert_eq!(nav.first, 1);
    assert_eq!(nav.selected, Some(Item::Key(InstrumentKeys::Drums, 0)));
    tap(&mut nav, &mut input, Button::Right);
    tap(&mut nav, &mut input, Button::Cross);
    assert!(input.key(1, true));
    assert!(input.captured_click);
    input.key(1, false);
    assert!(!input.captured_click);
    assert!(input.controls_changed);
    assert_eq!(input.controls.read(0), 0);
    assert_eq!(input.keyboard.keys(InstrumentKeys::Drums)[0], [112, 1]);
    assert_eq!(input.keyboard.keys(InstrumentKeys::Strings)[6], [40, 1]);
    input.binding_scroll.wheel = -1200;
    nav.scroll(&mut input, &items);
    assert_eq!(nav.first, 5);
    input.binding_scroll.wheel = 1200;
    nav.scroll(&mut input, &items);
    assert_eq!(nav.first, 0);
}

#[test]
fn repeated_hover_is_silent_and_activation_takes_priority_over_focus() {
    let mut input = Input::default();
    let mut nav = Navigation::default();
    assert_eq!(nav.take_cue(true), None);
    nav.focus(&mut input, Some(Item::Controls));
    assert_eq!(nav.take_cue(true), Some(Cue::Focus));
    nav.focus(&mut input, Some(Item::Controls));
    assert_eq!(nav.take_cue(true), None);
    nav.activate(&mut input);
    assert_eq!(nav.take_cue(true), Some(Cue::Select));
    assert_eq!(nav.take_cue(true), None);
    tap(&mut nav, &mut input, Button::Down);
    assert_eq!(nav.take_cue(true), Some(Cue::Focus));
    tap(&mut nav, &mut input, Button::Right);
    assert_eq!(nav.take_cue(true), Some(Cue::Focus));
    tap(&mut nav, &mut input, Button::Right);
    assert_eq!(nav.take_cue(true), None);
    nav.back(&mut input);
    assert_eq!(nav.take_cue(true), Some(Cue::Back));
    nav.focus(&mut input, None);
    assert_eq!(nav.take_cue(false), None);
    nav.focus(&mut input, Some(Item::Controls));
    assert_eq!(nav.take_cue(true), Some(Cue::Focus));
    nav.focus(&mut input, None);
    assert_eq!(nav.take_cue(true), Some(Cue::Focus));
}

#[test]
fn only_the_last_row_leads_to_controls_and_held_confirm_never_skips_a_page() {
    let mut nav = Navigation::default();
    let mut input = Input::default();
    let down = Button::Down as u16;
    let confirm = Button::Cross as u16;
    let items = [Item::Controls];
    assert!(!nav.route(&mut input, 1, down, false, &items));
    assert!(!nav.route(&mut input, 1, down, true, &items));
    nav.route(&mut input, 1, 0, true, &items);
    assert!(nav.route(&mut input, 1, down, true, &items));
    assert_eq!(nav.selected, Some(Item::Controls));
    for _ in 0..3 {
        assert!(nav.route(&mut input, 1, confirm, true, &items));
    }
    assert_eq!(nav.selected, Some(Item::Tab(Tab::Desktop)));
    assert!(nav.back(&mut input));
    assert_eq!(nav.selected, Some(Item::Controls));
    assert!(!nav.back(&mut input));
    let up = Button::Up as u16;
    assert!(nav.route(&mut input, 1, up, true, &items));
    assert_eq!(nav.selected, None);
    assert!(nav.route(&mut input, 1, up, true, &items));
    assert!(!nav.route(&mut input, 1, 0, true, &items));
    assert!(!nav.route(&mut input, 1, up, true, &items));
}
