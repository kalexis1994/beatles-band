//! The three native MicInputArrow objects own the singer symbols and audio
//! animations. Only their placement and visibility belong to the selector.
use super::super::projection::{Camera, scalar, vector};
use super::{Component, Directory, GROUP, Guest, INVALIDATE_TRANSFORM, Memory, word};
use crate::local_lobby::microphones::LIMIT;

pub(super) const ARROW: u32 = 0xad55d8;
const TRANSFORM: u32 = 0x40;
const GROUP_TRANSFORM: u32 = 0x50;
const VOCAL_SEAT: usize = 2;
const ROW_SCALE: f32 = 0.37;
pub(in crate::menu) type Anchors = [Option<[f32; 2]>; LIMIT];

struct Arrow {
    component: Component,
    showing: u8,
    position: [u8; 12],
    scale: [[u8; 4]; 2],
}

impl Arrow {
    fn validate(&self, memory: &Memory<'_>, group: Component) -> Option<()> {
        self.component.validate(memory)?;
        let transform = memory.read::<16>(self.component.base + TRANSFORM)?;
        (word(&transform, 0)? == 0xad5678 && word(&transform, 12)? == group.base + GROUP_TRANSFORM)
            .then_some(())
    }
}

pub(super) struct Meters {
    parent: Component,
    group: Component,
    showing: u8,
    arrows: [Arrow; LIMIT],
}

impl Meters {
    pub(super) fn bind(memory: &Memory<'_>, panels: [u32; 4]) -> Option<Self> {
        let directory = Directory::read(memory, panels[VOCAL_SEAT])?;
        let parent = directory.component(memory, "draw_order.grp", GROUP)?;
        let group = directory.component(memory, "arrows.grp", GROUP)?;
        let [showing] = memory.read(group.base + 0x14)?;
        if showing > 1 {
            return None;
        }
        let bind = |name| {
            let component = directory.component(memory, name, ARROW)?;
            let [showing] = memory.read(component.base + 4)?;
            if showing > 1 {
                return None;
            }
            let t = component.base + TRANSFORM;
            let arrow = Arrow {
                component,
                showing,
                position: memory.read(t + 0x50)?,
                scale: [memory.read(t + 0x20)?, memory.read(t + 0x48)?],
            };
            arrow.validate(memory, group)?;
            Some(arrow)
        };
        let arrows = [
            bind("arrow0.mia")?,
            bind("arrow1.mia")?,
            bind("arrow2.mia")?,
        ];
        Some(Self {
            parent,
            group,
            showing,
            arrows,
        })
    }

    pub(super) fn apply(
        &self,
        memory: &Memory<'_>,
        guest: &impl Guest,
        set: &impl Fn(u32, &[u8]) -> Option<bool>,
        root: u32,
        anchors: Option<Anchors>,
    ) -> Option<()> {
        self.group.validate(memory)?;
        self.parent.validate(memory)?;
        for arrow in &self.arrows {
            arrow.validate(memory, self.group)?;
        }
        let parent = self.parent.base + GROUP_TRANSFORM;
        let group = memory.read::<0x60>(self.group.base + GROUP_TRANSFORM)?;
        if word(&group, 0)? != 0xafc958 || word(&group, 12)? != parent {
            return None;
        }
        let mut positions = self.arrows.each_ref().map(|a| a.position);
        if let Some(targets) = anchors
            && targets.iter().any(Option::is_some)
        {
            let camera = Camera::read(memory, word(&memory.read::<0x204>(root)?, 0x200)?)?;
            let frame = memory.read::<0xa0>(parent)?;
            if word(&frame, 0)? != 0xafc958 {
                return None;
            }
            let origin = vector(&frame, 0x90)?;
            let right = vector(&frame, 0x60)?;
            let up = vector(&frame, 0x80)?;
            let [x, _, z] = vector(&group, 0x50)?;
            let sx = scalar(&group, 0x20)?;
            let sz = scalar(&group, 0x48)?;
            if sx.abs() < 0.001 || sz.abs() < 0.001 {
                return None;
            }
            for (position, target) in positions.iter_mut().zip(targets) {
                if let Some(target) = target {
                    let [px, pz] = camera.plane_position(origin, right, up, target)?;
                    position[..4].copy_from_slice(&((px - x) / sx).to_be_bytes());
                    position[8..].copy_from_slice(&((pz - z) / sz).to_be_bytes());
                }
            }
        }
        let showing = anchors.map_or(self.showing, |targets| {
            u8::from(targets.iter().any(Option::is_some))
        });
        set(self.group.base + 0x14, &[showing])?;
        for (index, arrow) in self.arrows.iter().enumerate() {
            let visible =
                anchors.map_or(arrow.showing, |targets| u8::from(targets[index].is_some()));
            let t = arrow.component.base + TRANSFORM;
            set(arrow.component.base + 4, &[visible])?;
            let mut changed = set(t + 0x50, &positions[index])?;
            for (offset, original) in [0x20, 0x48].into_iter().zip(arrow.scale) {
                let scale = if anchors.is_some() {
                    (f32::from_be_bytes(original) * ROW_SCALE).to_be_bytes()
                } else {
                    original
                };
                changed |= set(t + offset, &scale)?;
            }
            if changed {
                guest.call(INVALIDATE_TRANSFORM, [t.into(), 0, 0, 0])?;
            }
        }
        Some(())
    }
}
