//! The same projected component drives both the decoration and its hit targets.
use super::{
    Item, Navigation,
    navigation::AudioControl,
    page::{Label, Role},
};
use crate::{
    Input,
    display::{Anisotropy, AntiAliasing, Control, Reconstruction, ScalingProfile, SceneQuality},
    display_art::{Arrows, Artwork, Check},
    menu::layout::{Bounds, Target},
};

pub(super) const VALUE: f32 = 7.15;

/// The last native row can be centered or right aligned. Place the checkbox
/// outside the localized label and include its full height in the same hit target.
pub(super) fn trailing_check(target: &mut Target, pitch: f32, enabled: bool) -> Check {
    let bounds = target.bounds;
    let x = bounds.center_x() + bounds.width() * 0.5 + pitch * 0.8;
    let y = bounds.center_y();
    let half_width = pitch * 0.45;
    let half_height = half_width * 1920. / 1080.;
    target.bounds = bounds.union(Bounds::between(
        [x - half_width, y - half_height],
        [x + half_width, y + half_height],
    ));
    Check {
        center: [(x * 1920.).round() as i32, (y * 1080.).round() as i32],
        radius: (pitch * 1920. * 0.32).round() as i32,
        enabled,
    }
}
const ARROW_BASE: u32 = 0xf200_0000;
const VALUE_BASE: u32 = ARROW_BASE + 0x100;

pub(super) fn is_part(id: u32) -> bool {
    is_arrow(id) || (VALUE_BASE..VALUE_BASE + Control::SELECTORS as u32).contains(&id)
}

pub(super) fn is_arrow(id: u32) -> bool {
    (ARROW_BASE..ARROW_BASE + 2 * Control::SELECTORS as u32).contains(&id)
        || super::midi_arrows::is_arrow(id)
}

pub(super) fn is_forward(id: u32) -> bool {
    id & 1 == 1
}

pub(super) fn compose(input: &Input, nav: &Navigation, rows: Vec<(Item, String)>) -> Vec<Label> {
    let labels = &input.labels;
    if let Some(seconds) = nav.review_seconds {
        return super::display_confirmation::compose(labels, nav, seconds, rows);
    }
    let mut page = Vec::new();
    let mut next_row = -1.9;
    // Reserve space for the two tabs and the fixed Apply row.
    let row_spacing = match rows.len().saturating_sub(3) {
        0..=5 => 1.6,
        6 => 1.35,
        7 => 1.16,
        _ => 1.06,
    };
    for (item, caption) in rows {
        let selected = nav.selected == Some(item);
        if let Item::OutputTab(tab) = item {
            page.push(Label::new(
                Role::Button(item),
                caption,
                super::tabs::output_center(tab),
                -3.85,
                selected || tab == nav.output_tab,
            ));
            continue;
        }
        let Item::Output(control) = item else {
            continue;
        };
        let row = if control == Control::Apply {
            6.65
        } else {
            next_row
        };
        next_row += row_spacing;
        let filters = nav.output.scene_quality.filters();
        let value = match control {
            Control::FrameLimit => Some(
                nav.output
                    .frame_limit
                    .fps()
                    .map_or_else(|| labels.pc_unlimited.to_string(), |fps| fps.to_string()),
            ),
            Control::Mode => Some(if nav.output.fullscreen {
                labels.pc_fullscreen.to_string()
            } else {
                labels.pc_window.to_string()
            }),
            Control::Resolution | Control::SceneResolution => {
                let [w, h] = if control == Control::SceneResolution {
                    nav.output.scene_resolution.size()
                } else {
                    nav.output.resolution.size()
                };
                Some(format!("{w} X {h}"))
            }
            Control::SceneQuality => Some(match nav.output.scene_quality {
                SceneQuality::Classic => labels.pc_classic.to_string(),
                SceneQuality::Balanced => labels.pc_balanced.to_string(),
                SceneQuality::High => labels.pc_high.to_string(),
                SceneQuality::Custom(_) => labels.pc_custom_quality.to_string(),
            }),
            Control::AntiAliasing => Some(match filters.anti_aliasing {
                AntiAliasing::Off => labels.pc_aa_off.to_string(),
                AntiAliasing::Standard => labels.pc_aa_standard.to_string(),
                AntiAliasing::High => labels.pc_aa_high.to_string(),
            }),
            Control::Reconstruction => Some(match nav.output.reconstruction {
                Reconstruction::Off => labels.pc_aa_off.to_string(),
                Reconstruction::Dlss => "NVIDIA DLSS".into(),
                Reconstruction::Fsr => "AMD FSR 3.1".into(),
            }),
            Control::ScalingProfile => Some(match nav.output.scaling_profile {
                ScalingProfile::Native if nav.output.reconstruction == Reconstruction::Dlss => {
                    "DLAA".into()
                }
                ScalingProfile::Native => labels.pc_native_aa.to_string(),
                ScalingProfile::Quality => labels.pc_scaling_quality.to_string(),
                ScalingProfile::Balanced => labels.pc_scaling_balanced.to_string(),
                ScalingProfile::Performance => labels.pc_scaling_performance.to_string(),
            }),
            Control::Anisotropy => Some(match filters.anisotropy {
                Anisotropy::Native => labels.pc_native_filter.to_string(),
                Anisotropy::X4 => "4X".into(),
                Anisotropy::X8 => "8X".into(),
                Anisotropy::X16 => "16X".into(),
            }),
            Control::EnhancedFocus => Some(if filters.enhanced_focus {
                labels.pc_enhanced.to_string()
            } else {
                labels.pc_native_filter.to_string()
            }),
            Control::Hdr if !input.display.hdr_available => Some(labels.pc_unavailable.to_string()),
            _ => None,
        };
        let editing = selected && nav.editing_output.is_some();
        page.push(Label::new(
            Role::Button(item),
            caption,
            0.,
            row,
            selected && !editing,
        ));
        if let Some(value) = value {
            page.push(Label::new(Role::Caption, value, VALUE, row, editing));
        }
    }
    page
}

pub(super) fn style(
    guest: &impl super::Guest,
    button: &mut super::NativeButton,
    role: &Role,
    pitch: f32,
) -> Option<()> {
    match role {
        Role::Button(Item::Output(Control::Apply) | Item::Device(AudioControl::Apply)) => {}
        Role::Button(Item::Output(_) | Item::Device(_)) => {
            if !guest.initialize(button.base + 0x190, &0x24u32.to_be_bytes()) {
                return None;
            }
            button.mixed_case(guest, pitch * 14.8)?;
        }
        Role::Caption => button.mixed_case(guest, pitch * 9.)?,
        _ => {}
    }
    Some(())
}

#[derive(Default)]
pub(super) struct Widgets {
    pub art: Artwork,
    pub targets: Vec<(Target, Item)>,
}

impl Widgets {
    pub fn project(
        &mut self,
        nav: &Navigation,
        control: Control,
        target: Target,
        track: [[f32; 2]; 2],
        hdr_available: bool,
    ) {
        let check = control
            .check(nav.output)
            .filter(|_| control != Control::Hdr || hdr_available);
        self.project_row(
            nav,
            Item::Output(control),
            target,
            track,
            control.selector(),
            check,
        );
    }

    pub fn project_audio(
        &mut self,
        nav: &Navigation,
        control: AudioControl,
        target: Target,
        track: [[f32; 2]; 2],
    ) {
        let (selector, check) = match control {
            AudioControl::Output => (Some(0), None),
            AudioControl::Microphone => (Some(1), None),
            AudioControl::Volume => (Some(2), None),
            AudioControl::Test => (None, None),
            AudioControl::Monitor => (None, Some((0, nav.audio.draft.monitor))),
            AudioControl::Apply => (None, None),
        };
        self.project_row(nav, Item::Device(control), target, track, selector, check);
    }

    fn project_row(
        &mut self,
        nav: &Navigation,
        item: Item,
        mut target: Target,
        track: [[f32; 2]; 2],
        selector: Option<usize>,
        check: Option<(usize, bool)>,
    ) {
        let [[anchor, _], [end, _]] = track;
        let pitch = end - anchor;
        if !(0.001..0.1).contains(&pitch) {
            return;
        }
        let y = target.bounds.center_y();
        let half = pitch * 1920. / 1080. * 0.5;
        let row = |a: f32, b: f32| {
            Bounds::between(
                [anchor + a * pitch, y - half],
                [anchor + b * pitch, y + half],
            )
        };
        let center_y = (y * 1080.).round() as i32;
        if item == Item::Device(AudioControl::Test) {
            self.art.input_meter = Some(crate::display_art::MeterBar {
                center: [((anchor + VALUE * pitch) * 1920.).round() as i32, center_y],
                width: (pitch * 1920. * 10.9).round() as i32,
                reading: nav.audio.reading,
            });
            target.bounds = target.bounds.union(row(0., VALUE + 5.45));
        }
        if let Some(index) = selector {
            let ends = [VALUE - 5.35, VALUE + 5.35];
            self.art.selectors[index] = Some(Arrows {
                ends: ends.map(|x| ((anchor + x * pitch) * 1920.).round() as i16),
                y: (y * 1080.).round() as i16,
                height: (pitch * 1920. * 0.65).round() as i16,
                focused: nav
                    .arrow
                    .is_some_and(|id| is_arrow(id) && nav.selected == Some(item)),
            });
            for (i, x) in ends.into_iter().enumerate() {
                let mut arrow = target;
                arrow.id = ARROW_BASE + (index * 2 + i) as u32;
                arrow.bounds = row(x - 0.82, x + 0.82);
                self.targets.push((arrow, item));
            }
            self.targets.push((
                Target {
                    id: VALUE_BASE + index as u32,
                    bounds: row(ends[0] + 0.82, ends[1] - 0.82),
                    ..target
                },
                item,
            ));
        } else if let Some((index, enabled)) = check {
            self.art.checks[index] = Some(Check {
                center: [((anchor + 1.24 * pitch) * 1920.).round() as i32, center_y],
                radius: (pitch * 1920. * 0.54).round() as i32,
                enabled,
            });
            target.bounds = target.bounds.union(row(0., 2.1));
        }
        self.targets.push((target, item));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::layout::Layout;

    #[test]
    fn trailing_check_follows_a_moved_or_resized_label() {
        for (left, right, pitch) in [(0.1, 0.6, 0.05), (0.35, 0.72, 0.025)] {
            let mut target = button();
            target.bounds = Bounds::between([left, 0.2], [right, 0.24]);
            let check = trailing_check(&mut target, pitch, true);
            let x = check.center[0] as f32 / 1920.;
            let y = check.center[1] as f32 / 1080.;
            assert!(x - check.radius as f32 / 1920. > right);
            assert_eq!(target.id, 77);
            assert!(target.bounds.contains([x, y]));
            assert!(target.bounds.contains([(left + right) / 2., y]));
        }
    }

    fn button() -> Target {
        Target {
            id: 77,
            bounds: Bounds::between([0.15, 0.3], [0.4, 0.34]),
            action: None,
            anchor: [0.; 3],
            scale: [1.; 2],
        }
    }

    #[test]
    fn unavailable_upscaling_leaves_no_caption_or_navigation_target() {
        let mut input = Input::default();
        input.display.available = true;
        let mut nav = Navigation::default();
        nav.focus(&mut input, Some(Item::Display));
        nav.activate(&mut input);
        let rows = nav.rows(&input);
        assert!(!rows.iter().any(|(item, _)| matches!(
            item,
            Item::Output(Control::Reconstruction | Control::ScalingProfile)
        )));
        let page = compose(&input, &nav, rows);
        assert!(
            !page
                .iter()
                .any(|label| label.text.contains("DLSS") || label.text.contains("FSR"))
        );
        let graphics_rows = page
            .iter()
            .filter(|label| matches!(label.role, Role::Button(Item::Output(_))))
            .count();
        assert_eq!(graphics_rows, 7);
    }

    #[test]
    fn arrow_hit_areas_follow_the_owner_and_have_distinct_actions() {
        for anchor in [0.41, 0.49] {
            let mut nav = Navigation::default();
            let mut widgets = Widgets::default();
            let mut input = Input::default();
            let control = Control::Resolution;
            nav.selected = Some(Item::Output(control));
            widgets.project(
                &nav,
                control,
                button(),
                [[anchor, 0.32], [anchor + 0.02, 0.32]],
                true,
            );
            let arrows = widgets.art.selectors[1].unwrap();
            let layout = Layout {
                rows: widgets.targets.into_iter().map(|(t, _)| t).collect(),
                ..Layout::default()
            };
            for (x, width) in arrows.ends.into_iter().zip([1600, 1920]) {
                let id = layout.hit([x as f32 / 1920., 0.32]).unwrap();
                assert!(is_part(id));
                nav.arrow = Some(id);
                nav.activate(&mut input);
                assert_eq!(nav.output.resolution.size()[0], width);
            }
            assert!(!is_part(button().id));
        }
    }

    #[test]
    fn internal_resolution_arrows_change_only_the_scene_across_layouts() {
        for (anchor, pitch) in [(0.39, 0.017), (0.55, 0.024)] {
            let mut nav = Navigation::default();
            let mut widgets = Widgets::default();
            let mut input = Input::default();
            let control = Control::SceneResolution;
            nav.selected = Some(Item::Output(control));
            let original_output = nav.output.resolution;
            widgets.project(
                &nav,
                control,
                button(),
                [[anchor, 0.32], [anchor + pitch, 0.32]],
                true,
            );
            let arrows = widgets.art.selectors[control.selector().unwrap()].unwrap();
            let layout = Layout {
                rows: widgets
                    .targets
                    .into_iter()
                    .map(|(target, _)| target)
                    .collect(),
                ..Layout::default()
            };
            for (x, width) in arrows.ends.into_iter().zip([3840, 1920]) {
                let id = layout.hit([x as f32 / 1920., 0.32]).unwrap();
                assert!(is_arrow(id));
                nav.arrow = Some(id);
                nav.activate(&mut input);
                assert_eq!(nav.output.scene_resolution.size()[0], width);
                assert_eq!(nav.output.resolution, original_output);
                assert!(input.display.pending.is_none());
            }
        }
    }

    #[test]
    fn scene_quality_arrows_follow_the_component_without_reusing_value_ids() {
        for (anchor, pitch) in [(0.39, 0.017), (0.55, 0.024)] {
            let mut nav = Navigation::default();
            let mut widgets = Widgets::default();
            let mut input = Input::default();
            let control = Control::SceneQuality;
            nav.selected = Some(Item::Output(control));
            widgets.project(
                &nav,
                control,
                button(),
                [[anchor, 0.32], [anchor + pitch, 0.32]],
                true,
            );
            let arrows = widgets.art.selectors[2].unwrap();
            let layout = Layout {
                rows: widgets.targets.iter().map(|(target, _)| *target).collect(),
                ..Layout::default()
            };
            for (x, quality) in arrows
                .ends
                .into_iter()
                .zip([SceneQuality::Balanced, SceneQuality::High])
            {
                let id = layout.hit([x as f32 / 1920., 0.32]).unwrap();
                assert!(is_arrow(id));
                nav.arrow = Some(id);
                nav.activate(&mut input);
                assert_eq!(nav.output.scene_quality, quality);
            }
            let value = layout.hit([anchor + VALUE * pitch, 0.32]).unwrap();
            assert!(is_part(value) && !is_arrow(value));
            assert!(
                widgets
                    .targets
                    .iter()
                    .all(|(_, owner)| *owner == Item::Output(control))
            );
        }
    }

    #[test]
    fn graphics_arrows_are_distinct_and_target_their_own_component() {
        let mut ids = std::collections::HashSet::new();
        for (index, control) in [
            Control::SceneQuality,
            Control::AntiAliasing,
            Control::Anisotropy,
            Control::EnhancedFocus,
            Control::Reconstruction,
            Control::ScalingProfile,
            Control::FrameLimit,
        ]
        .into_iter()
        .enumerate()
        {
            let mut widgets = Widgets::default();
            let mut nav = Navigation::default();
            let mut input = Input::default();
            input.display.reconstruction_support = 3;
            let item = Item::Output(control);
            nav.focus(&mut input, Some(item));
            let anchor = 0.42 + index as f32 * 0.02;
            widgets.project(
                &nav,
                control,
                button(),
                [[anchor, 0.32], [anchor + 0.02, 0.32]],
                true,
            );
            assert_eq!(widgets.targets.len(), 4);
            let original = nav.output;
            for (target, owner) in widgets.targets {
                assert_eq!(owner, item);
                if target.id != button().id {
                    assert!(is_part(target.id) && ids.insert(target.id));
                }
                if is_arrow(target.id) {
                    nav.arrow = Some(target.id);
                    nav.activate(&mut input);
                    assert_eq!(nav.output == original, is_forward(target.id));
                }
            }
        }
    }

    #[test]
    fn performance_check_follows_its_owner_and_does_not_toggle_vsync() {
        let mut nav = Navigation::default();
        nav.output.show_performance = true;
        nav.output.vsync = false;
        for (anchor, pitch) in [(0.4, 0.018), (0.54, 0.024)] {
            let mut widgets = Widgets::default();
            widgets.project(
                &nav,
                Control::ShowPerformance,
                button(),
                [[anchor, 0.3], [anchor + pitch, 0.3]],
                false,
            );
            let check = widgets.art.checks[2].unwrap();
            let (target, item) = widgets.targets[0];
            assert_eq!(item, Item::Output(Control::ShowPerformance));
            assert!(check.enabled && widgets.art.checks[1].is_none());
            assert!(
                target
                    .bounds
                    .contains([check.center[0] as f32 / 1920., 0.32])
            );
        }
    }

    #[test]
    fn audio_controls_move_with_the_panel_and_keep_their_own_actions() {
        let mut nav = Navigation::default();
        nav.audio.draft.monitor = true;
        for (anchor, pitch) in [(0.38, 0.02), (0.51, 0.026)] {
            let mut widgets = Widgets::default();
            for control in [
                AudioControl::Output,
                AudioControl::Microphone,
                AudioControl::Monitor,
            ] {
                widgets.project_audio(
                    &nav,
                    control,
                    button(),
                    [[anchor, 0.3], [anchor + pitch, 0.3]],
                );
                assert!(
                    widgets
                        .targets
                        .iter()
                        .all(|(_, owner)| *owner == Item::Device(control))
                );
                if control == AudioControl::Monitor {
                    let check = widgets.art.checks[0].unwrap();
                    assert!(
                        check.enabled
                            && widgets.targets[0]
                                .0
                                .bounds
                                .contains([check.center[0] as f32 / 1920., 0.32])
                    );
                } else {
                    let arrows = widgets
                        .targets
                        .iter()
                        .filter(|(t, _)| is_arrow(t.id))
                        .map(|(t, _)| is_forward(t.id))
                        .collect::<Vec<_>>();
                    assert_eq!(arrows, [false, true]);
                }
                widgets.targets.clear();
            }
        }
    }

    #[test]
    fn meter_and_volume_targets_follow_their_own_buttons() {
        for (anchor, pitch) in [(0.4, 0.018), (0.54, 0.024)] {
            let mut nav = Navigation::default();
            let mut input = Input::default();
            let mic = microphone_input::EndpointId(7);
            input.lobby.microphones.update(
                [microphone_input::Endpoint {
                    id: mic,
                    name: "Test".into(),
                    channels: 1,
                }]
                .into_iter(),
            );
            let mut widgets = Widgets::default();
            let track = [[anchor, 0.3], [anchor + pitch, 0.3]];
            widgets.project_audio(&nav, AudioControl::Test, button(), track);
            let meter = widgets.art.input_meter.unwrap();
            let (target, item) = widgets.targets.pop().unwrap();
            assert_eq!(item, Item::Device(AudioControl::Test));
            assert!(target.bounds.contains([
                meter.center[0] as f32 / 1920.,
                meter.center[1] as f32 / 1080.
            ]));
            assert!(meter.reading.is_none());
            widgets.project_audio(&nav, AudioControl::Volume, button(), track);
            nav.focus(&mut input, Some(Item::Device(AudioControl::Volume)));
            let arrow = widgets
                .targets
                .iter()
                .find(|(t, _)| is_arrow(t.id) && is_forward(t.id))
                .unwrap()
                .0;
            nav.arrow = Some(arrow.id);
            nav.activate(&mut input);
            assert_eq!(nav.audio.draft.volume(mic), 105);
            assert_eq!(input.audio.volume(mic), 100);
            assert!(!nav.audio.draft.monitor);
        }
    }

    #[test]
    fn check_and_caption_share_the_same_identity() {
        let mut widgets = Widgets::default();
        widgets.project(
            &Navigation::default(),
            Control::Vsync,
            button(),
            [[0.4, 0.32], [0.42, 0.32]],
            true,
        );
        let check = widgets.art.checks[1].unwrap();
        assert!(check.enabled);
        let (target, _) = widgets.targets[0];
        assert_eq!(target.id, 77);
        assert!(
            target
                .bounds
                .contains([check.center[0] as f32 / 1920., 0.32])
        );
        assert!(target.bounds.contains([0.22, 0.32]));
    }
}
