//! Project a single layout for the full tab hit areas and the vector trim.
use super::{Item, Navigation, navigation::Tab};
use crate::{
    menu::layout::{Bounds, Target},
    settings_art::TabStrip,
};

// Local edges in row pitches. The desktop tab needs more space for translations.
const EDGES: [f32; 4] = [-14.5, -1.6, 6.5, 14.5];

pub(super) fn center(tab: Tab) -> f32 {
    let i = tab as usize;
    (EDGES[i] + EDGES[i + 1]) * 0.5
}

pub(super) fn project(nav: &Navigation, targets: [Option<&mut Target>; 3]) -> Option<TabStrip> {
    let [Some(first), Some(middle), Some(last)] = targets else {
        return None;
    };
    let span = last.bounds.center_x() - first.bounds.center_x();
    let pitch = span / (center(Tab::Midi) - center(Tab::Desktop));
    if !(0.001..0.1).contains(&pitch) {
        return None;
    }
    let center_y = middle.bounds.center_y();
    let height = pitch * 1920. / 1080. * 1.55;
    let origin = middle.bounds.center_x() - center(Tab::Gamepad) * pitch;
    let edges = EDGES.map(|offset| origin + offset * pitch);
    if edges[0] < 0. || edges[3] > 1. {
        return None;
    }
    for (i, target) in [first, middle, last].into_iter().enumerate() {
        target.bounds = Bounds::between(
            [edges[i], center_y - height / 2.],
            [edges[i + 1], center_y + height / 2.],
        );
    }
    Some(TabStrip {
        edges: edges.map(|x| (x * 1920.).round() as i32),
        y: (center_y * 1080.).round() as i32,
        height: (height * 1080.).round() as i32,
        active: nav.tab as usize,
        focus: if let Some(Item::Tab(tab)) = nav.selected {
            Some(tab as usize)
        } else {
            None
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings_art::SettingsArt;

    #[test]
    fn hovering_another_tab_preserves_the_active_page_and_expands_its_hit_area() {
        let mut nav = Navigation::default();
        nav.selected = Some(Item::Tab(Tab::Gamepad));
        let mut targets = [Tab::Desktop, Tab::Gamepad, Tab::Midi].map(|tab| {
            let x = 0.5 + center(tab) * 0.02;
            Target {
                id: tab as u32,
                bounds: Bounds::between([x - 0.01, 0.28], [x + 0.01, 0.31]),
                action: None,
                anchor: [0.; 3],
                scale: [1.; 2],
            }
        });
        assert!(project(&nav, [None, None, None]).is_none());
        let tabs = project(&nav, targets.each_mut().map(Some)).unwrap();
        assert_eq!(tabs.active, 0);
        assert_eq!(tabs.focus, Some(1));
        for (index, target) in targets.iter().enumerate() {
            assert_eq!(target.id, index as u32);
            let extent = target.bounds.width() * 1920.;
            assert!(extent > 100.);
            assert!((extent - (tabs.edges[index + 1] - tabs.edges[index]) as f32).abs() < 1.);
        }
        let svg = SettingsArt { tabs, grid: None }.svg(1664, 1024, 128, 32);
        assert!(resvg::usvg::Tree::from_str(&svg, &Default::default()).is_ok());
    }
}
