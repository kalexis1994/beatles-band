//! MIDI selectors own a pair of pointer actions per editable row.
//! The endpoint list, paging and reset actions are not selectors.
use super::{Item, navigation::MidiControl};
use crate::{
    display_art::Arrows,
    menu::layout::{Bounds, Target},
    midi_profiles::CHANNEL_COUNT,
    settings_art::MidiArrows,
};

const BASE: u32 = 0xf200_0200;

pub(super) fn is_arrow(id: u32) -> bool {
    (BASE..BASE + 2 * (CHANNEL_COUNT as u32 + 2)).contains(&id)
}

fn slot(control: MidiControl) -> Option<usize> {
    match control {
        MidiControl::Mode => Some(0),
        MidiControl::Instrument(None) => Some(1),
        MidiControl::Instrument(Some(channel)) if channel < CHANNEL_COUNT => Some(channel + 2),
        _ => None,
    }
}

pub(super) fn project(
    art: &mut MidiArrows,
    targets: &mut Vec<(Target, Item)>,
    item: Item,
    owner: Target,
    focused: bool,
    pitch: f32,
) {
    let Item::Midi(control) = item else { return };
    let Some(slot) = slot(control) else { return };
    let bounds = owner.bounds;
    let h = bounds.height();
    let half = h * 1080. / 1920. * 0.5;
    let y = bounds.center_y();
    if !(0.001..0.1).contains(&pitch) {
        return;
    }
    let span = match control {
        MidiControl::Instrument(Some(_)) => 3.85,
        _ => 6.35,
    };
    let radius = (pitch * span).max(bounds.width() / 2. + half * 0.95);
    let ends = [-1., 1.].map(|side| bounds.center_x() + side * radius);
    art[slot] = Some(Arrows {
        ends: ends.map(|x| (x * 1920.).round() as i16),
        y: (y * 1080.).round() as i16,
        height: (h * 1080. * 0.62).round() as i16,
        focused,
    });
    for (direction, x) in ends.into_iter().enumerate() {
        let target = Target {
            id: BASE + (slot * 2 + direction) as u32,
            bounds: Bounds::between([x - half, y - h / 2.], [x + half, y + h / 2.]),
            ..owner
        };
        targets.push((target, item));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actions_follow_their_channel_and_cannot_collide_with_display_arrows() {
        let mut ids = std::collections::HashSet::new();
        for channel in 0..CHANNEL_COUNT {
            let item = Item::Midi(MidiControl::Instrument(Some(channel)));
            for (x, h) in [(0.22, 0.02), (0.61, 0.035)] {
                let mut art = MidiArrows::default();
                let mut targets = Vec::new();
                let owner = Target {
                    id: 37,
                    bounds: Bounds::between([x, 0.3], [x + 0.2, 0.3 + h]),
                    action: None,
                    anchor: [0.; 3],
                    scale: [1.; 2],
                };
                project(&mut art, &mut targets, item, owner, false, h * 0.5);
                let pair = art[channel + 2].unwrap();
                assert_eq!(targets.len(), 2);
                for ((target, action), center) in targets.iter().zip(pair.ends) {
                    assert_eq!(*action, item);
                    assert!(is_arrow(target.id));
                    assert!(
                        target
                            .bounds
                            .contains([center as f32 / 1920., pair.y as f32 / 1080.])
                    );
                    ids.insert(target.id);
                }
            }
        }
        assert_eq!(ids.len(), CHANNEL_COUNT * 2);
        assert_eq!(slot(MidiControl::Reset), None);
        assert_eq!(slot(MidiControl::Input(0)), None);
    }
}
