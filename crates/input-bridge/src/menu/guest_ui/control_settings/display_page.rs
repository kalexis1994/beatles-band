//! The same projected component drives both the decoration and its hit targets.
use super::{
    Item, Navigation,
    page::{Label, Role},
};
use crate::{
    Input,
    display::{Control, SceneQuality},
    display_art::{Arrows, Artwork, Check},
    menu::layout::{Bounds, Target},
};

const VALUE: f32 = 7.15;
const ARROW_BASE: u32 = 0xf200_0000;
const VALUE_BASE: u32 = ARROW_BASE + 0x100;

pub(super) fn is_part(id: u32) -> bool {
    is_arrow(id) || (VALUE_BASE..VALUE_BASE + 3).contains(&id)
}

pub(super) fn is_arrow(id: u32) -> bool {
    (ARROW_BASE..ARROW_BASE + 6).contains(&id)
}

pub(super) fn is_forward(id: u32) -> bool {
    id & 1 == 1
}

pub(super) fn compose(input: &Input, nav: &Navigation, rows: Vec<(Item, String)>) -> Vec<Label> {
    let labels = &input.labels;
    let mut page = vec![Label::new(
        Role::PageTitle,
        labels.pc_display.to_string(),
        0.,
        -4.55,
        false,
    )];
    for (item, caption) in rows {
        let Item::Output(control) = item else {
            continue;
        };
        let selected = nav.selected == Some(item);
        let (row, value) = match control {
            Control::Mode => (
                -2.25,
                Some(if nav.output.fullscreen {
                    labels.pc_fullscreen.to_string()
                } else {
                    labels.pc_window.to_string()
                }),
            ),
            Control::Resolution => {
                let [w, h] = nav.output.resolution.size();
                (-0.85, Some(format!("{w} X {h}")))
            }
            Control::SceneQuality => (
                0.55,
                Some(match nav.output.scene_quality {
                    SceneQuality::Classic => labels.pc_classic.to_string(),
                    SceneQuality::Balanced => labels.pc_balanced.to_string(),
                    SceneQuality::High => labels.pc_high.to_string(),
                }),
            ),
            Control::Hdr => (
                1.95,
                (!input.display.hdr_available).then(|| labels.pc_unavailable.to_string()),
            ),
            Control::Vsync => (3.35, None),
            Control::UncappedGameplay => (4.75, None),
            Control::Apply => (6.65, None),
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
    source: u32,
    role: &Role,
    pitch: f32,
) -> Option<()> {
    match role {
        Role::PageTitle => {
            let size = f32::from_bits(guest.word(source.checked_add(0x18c)?)?);
            if !(1.0..=128.).contains(&size)
                || !guest.initialize(button.base + 0x18c, &(size * 1.55).to_be_bytes())
            {
                return None;
            }
        }
        Role::Button(Item::Output(control)) if *control != Control::Apply => {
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
        mut target: Target,
        track: [[f32; 2]; 2],
        hdr_available: bool,
    ) {
        let [[anchor, _], [end, _]] = track;
        let pitch = end - anchor;
        if !(0.001..0.1).contains(&pitch) {
            return;
        }
        let item = Item::Output(control);
        let y = target.bounds.center_y();
        let half = pitch * 1920. / 1080. * 0.66;
        let row = |a: f32, b: f32| {
            Bounds::between(
                [anchor + a * pitch, y - half],
                [anchor + b * pitch, y + half],
            )
        };
        let center_y = (y * 1080.).round() as i32;
        match control {
            Control::Mode | Control::Resolution | Control::SceneQuality => {
                let index = match control {
                    Control::Mode => 0,
                    Control::Resolution => 1,
                    Control::SceneQuality => 2,
                    _ => return,
                };
                let ends = [VALUE - 5.35, VALUE + 5.35];
                self.art.selectors[index] = Some(Arrows {
                    ends: ends.map(|x| ((anchor + x * pitch) * 1920.).round() as i32),
                    y: center_y,
                    height: (pitch * 1920. * 0.65).round() as i32,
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
            }
            Control::Hdr if !hdr_available => {}
            Control::Hdr | Control::Vsync | Control::UncappedGameplay => {
                let (index, enabled) = match control {
                    Control::Hdr => (0, nav.output.hdr),
                    Control::Vsync => (1, nav.output.vsync),
                    Control::UncappedGameplay => (2, nav.output.uncapped_gameplay),
                    _ => return,
                };
                self.art.checks[index] = Some(Check {
                    center: [((anchor + 1.24 * pitch) * 1920.).round() as i32, center_y],
                    radius: (pitch * 1920. * 0.54).round() as i32,
                    enabled,
                });
                target.bounds = target.bounds.union(row(0., 2.1));
            }
            Control::Apply => {}
        }
        self.targets.push((target, item));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::layout::Layout;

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
    fn gameplay_check_follows_its_owner_and_does_not_toggle_vsync() {
        let mut nav = Navigation::default();
        nav.output.uncapped_gameplay = true;
        nav.output.vsync = false;
        for (anchor, pitch) in [(0.4, 0.018), (0.54, 0.024)] {
            let mut widgets = Widgets::default();
            widgets.project(
                &nav,
                Control::UncappedGameplay,
                button(),
                [[anchor, 0.3], [anchor + pitch, 0.3]],
                false,
            );
            let check = widgets.art.checks[2].unwrap();
            let (target, item) = widgets.targets[0];
            assert_eq!(item, Item::Output(Control::UncappedGameplay));
            assert!(check.enabled && widgets.art.checks[1].is_none());
            assert!(
                target
                    .bounds
                    .contains([check.center[0] as f32 / 1920., 0.32])
            );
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
