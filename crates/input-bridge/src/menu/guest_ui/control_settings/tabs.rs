//! Project a single layout for the full tab hit areas and the vector trim.
use super::{
    Item, Navigation,
    navigation::{OutputTab, Tab},
};
use crate::{
    menu::layout::{Bounds, Target},
    settings_art::{ControllerTabs, TAB_COUNT, TabStrip},
};

// Local edges in row pitches. The desktop tab needs more space for translations.
#[cfg(windows)]
const EDGES: [f32; 5] = [-14.5, -2.5, 3.55, 7.95, 14.5];
#[cfg(not(windows))]
const EDGES: [f32; 4] = [-14.5, -1.6, 6.5, 14.5];

const OUTPUT_EDGES: [f32; 3] = [-14.5, 0., 14.5];

pub(super) fn output_center(tab: OutputTab) -> f32 {
    let i = tab as usize;
    (OUTPUT_EDGES[i] + OUTPUT_EDGES[i + 1]) * 0.5
}

pub(super) fn center(tab: Tab) -> f32 {
    let i = tab as usize;
    (EDGES[i] + EDGES[i + 1]) * 0.5
}

pub(super) fn pad_center(index: usize, count: usize) -> f32 {
    let width = (EDGES[TAB_COUNT] - EDGES[0]) / count as f32;
    EDGES[0] + (index as f32 + 0.5) * width
}

/// A subtab's entire segment is interactive. Its caption supplies the
/// vertical anchor and the parent strip supplies the available width.
pub(super) fn project_controllers(
    nav: &Navigation,
    strip: TabStrip,
    pads: &mut [(usize, Target)],
) -> Option<ControllerTabs> {
    let count = pads.len();
    if !(2..crate::local_lobby::PORT_COUNT).contains(&count) {
        return None;
    }
    let active = pads
        .iter()
        .position(|(port, _)| Some(*port) == nav.editing_port())?;
    let focus = pads
        .iter()
        .position(|(port, _)| Some(Item::Gamepad(*port)) == nav.selected);
    let width = (strip.edges[TAB_COUNT] - strip.edges[0]) as f32 / count as f32;
    let half_height = strip.height as f32 * 0.38 / 1080.;
    let y = pads.first()?.1.bounds.center_y();
    let mut centers = [0; crate::local_lobby::PORT_COUNT - 1];
    for (index, (_, target)) in pads.iter_mut().enumerate() {
        centers[index] = (target.bounds.center_x() * 1920.).round() as i32;
        let left = strip.edges[0] as f32 + width * index as f32;
        target.bounds = Bounds::between(
            [left / 1920., y - half_height],
            [(left + width) / 1920., y + half_height],
        );
    }
    Some(ControllerTabs {
        centers,
        active,
        focus,
        width: width.round() as i32,
        baseline: ((y + half_height * 0.87) * 1080.).round() as i32,
    })
}

pub(super) fn project(
    nav: &Navigation,
    targets: [Option<&mut Target>; TAB_COUNT],
) -> Option<TabStrip> {
    #[cfg(windows)]
    let [Some(first), Some(pad), Some(midi), Some(guitar)] = targets else {
        return None;
    };
    #[cfg(not(windows))]
    let [Some(first), Some(pad), Some(midi)] = targets else {
        return None;
    };
    let mut targets = [
        first,
        pad,
        midi,
        #[cfg(windows)]
        guitar,
    ];
    let focus = match nav.selected {
        Some(Item::Tab(tab)) => Some(tab as usize),
        _ => None,
    };
    project_strip(EDGES, &mut targets, nav.tab as usize, focus)
}

pub(super) fn project_output(
    nav: &Navigation,
    targets: [Option<&mut Target>; 2],
) -> Option<TabStrip<3>> {
    let [Some(first), Some(last)] = targets else {
        return None;
    };
    let focus = match nav.selected {
        Some(Item::OutputTab(tab)) => Some(tab as usize),
        _ => None,
    };
    project_strip(
        OUTPUT_EDGES,
        &mut [first, last],
        nav.output_tab as usize,
        focus,
    )
}

fn project_strip<const N: usize>(
    offsets: [f32; N],
    targets: &mut [&mut Target],
    active: usize,
    focus: Option<usize>,
) -> Option<TabStrip<N>> {
    if targets.len() < 2 || targets.len() + 1 != N {
        return None;
    }
    let first = targets.first()?.bounds;
    let span = targets.last()?.bounds.center_x() - first.center_x();
    let start = (offsets[0] + offsets[1]) * 0.5;
    let finish = (offsets[N - 2] + offsets[N - 1]) * 0.5;
    let pitch = span / (finish - start);
    if !(0.001..0.1).contains(&pitch) {
        return None;
    }
    let center_y = first.center_y();
    let height = pitch * 1920. / 1080. * 1.55;
    let origin = first.center_x() - start * pitch;
    let edges = offsets.map(|offset| origin + offset * pitch);
    if edges[0] < 0. || edges[N - 1] > 1. {
        return None;
    }
    for (i, target) in targets.iter_mut().enumerate() {
        target.bounds = Bounds::between(
            [edges[i], center_y - height / 2.],
            [edges[i + 1], center_y + height / 2.],
        );
    }
    Some(TabStrip {
        controllers: None,
        edges: edges.map(|x| (x * 1920.).round() as i32),
        y: (center_y * 1080.).round() as i32,
        height: (height * 1080.).round() as i32,
        active,
        focus,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings_art::SettingsArt;

    #[test]
    fn controller_subtabs_follow_projected_labels_and_keep_active_separate_from_hover() {
        let mut input = crate::Input::default();
        for port in [1, 3] {
            input
                .lobby
                .connection(port, Some(band_lobby::DeviceKind::Gamepad));
            input.lobby.profiles.connect(port, port as u32, "test");
        }
        let mut nav = Navigation::default();
        nav.focus(&mut input, Some(Item::Tab(Tab::Gamepad)));
        nav.activate(&mut input);
        nav.focus(&mut input, Some(Item::Gamepad(3)));
        let target = |id, x: f32, y: f32| Target {
            id,
            bounds: Bounds::between([x - 0.01, y - 0.01], [x + 0.01, y + 0.01]),
            action: None,
            anchor: [0.; 3],
            scale: [1.; 2],
        };
        let mut main = super::super::navigation::TABS
            .map(|tab| target(tab as u32, 0.5 + center(tab) * 0.02, 0.25));
        let mut tabs = project(&nav, main.each_mut().map(Some)).unwrap();
        let mut pads = [1, 3].map(|port| {
            (
                port,
                target(port as u32, 0.5 + pad_center(port / 2, 2) * 0.02, 0.31),
            )
        });
        assert!(project_controllers(&nav, tabs, &mut pads[..1]).is_none());
        let strip = project_controllers(&nav, tabs, &mut pads).unwrap();
        assert_eq!(strip.active, 0);
        assert_eq!(strip.focus, Some(1));
        for (i, (_, target)) in pads.iter().enumerate() {
            assert!((target.bounds.center_x() * 1920. - strip.centers[i] as f32).abs() < 1.);
            assert!((target.bounds.width() * 1920. - strip.width as f32).abs() < 1.);
        }
        tabs.controllers = Some(strip);
        let svg = SettingsArt {
            tabs,
            #[cfg(windows)]
            fret: None,
            grid: None,
            midi: Default::default(),
        }
        .svg(1664, 1024, 128, 32);
        assert!(resvg::usvg::Tree::from_str(&svg, &Default::default()).is_ok());
    }

    #[test]
    fn output_tabs_follow_the_panel_and_hover_keeps_the_active_tab() {
        let mut nav = Navigation::default();
        nav.selected = Some(Item::OutputTab(OutputTab::Display));
        for (origin, pitch) in [(0.48, 0.018), (0.51, 0.026)] {
            let mut targets = [OutputTab::Graphics, OutputTab::Display].map(|tab| {
                let x = origin + output_center(tab) * pitch;
                Target {
                    id: 17 + tab as u32,
                    bounds: Bounds::between([x - 0.02, 0.27], [x + 0.02, 0.31]),
                    action: None,
                    anchor: [0.; 3],
                    scale: [1.; 2],
                }
            });
            let tabs = project_output(&nav, targets.each_mut().map(Some)).unwrap();
            assert_eq!((tabs.active, tabs.focus), (0, Some(1)));
            assert_eq!(tabs.edges[1], (origin * 1920.).round() as i32);
            for (index, target) in targets.iter().enumerate() {
                assert_eq!(target.id, 17 + index as u32);
                assert!((target.bounds.width() - 14.5 * pitch).abs() < 0.00001);
            }
            let art = crate::display_art::Artwork {
                tabs: Some(tabs),
                ..Default::default()
            };
            let svg = art.svg(1664, 1024, 128, 32);
            assert!(resvg::usvg::Tree::from_str(&svg, &Default::default()).is_ok());
        }
    }

    #[test]
    fn hovering_another_tab_preserves_the_active_page_and_expands_its_hit_area() {
        let mut nav = Navigation::default();
        nav.selected = Some(Item::Tab(Tab::Gamepad));
        let mut targets = super::super::navigation::TABS.map(|tab| {
            let x = 0.5 + center(tab) * 0.02;
            Target {
                id: tab as u32,
                bounds: Bounds::between([x - 0.01, 0.28], [x + 0.01, 0.31]),
                action: None,
                anchor: [0.; 3],
                scale: [1.; 2],
            }
        });
        assert!(project(&nav, std::array::from_fn(|_| None)).is_none());
        let tabs = project(&nav, targets.each_mut().map(Some)).unwrap();
        assert_eq!(tabs.active, 0);
        assert_eq!(tabs.focus, Some(1));
        for (index, target) in targets.iter().enumerate() {
            assert_eq!(target.id, index as u32);
            let extent = target.bounds.width() * 1920.;
            assert!(extent > 100.);
            assert!((extent - (tabs.edges[index + 1] - tabs.edges[index]) as f32).abs() < 1.);
        }
        let svg = SettingsArt {
            tabs,
            #[cfg(windows)]
            fret: None,
            grid: None,
            midi: Default::default(),
        }
        .svg(1664, 1024, 128, 32);
        assert!(resvg::usvg::Tree::from_str(&svg, &Default::default()).is_ok());
    }
}
