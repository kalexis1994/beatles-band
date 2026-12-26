//! Keep the original difficulty controls, focus and player ownership.
//! Move each panel along its local right axis and raise the whole scene
//! together to keep the outer columns clear of the bright cloud artwork.
use super::super::{
    active_screen,
    projection::{Camera, vector},
};
use super::{
    Component, Directory, GROUP, Guest, INVALIDATE_TRANSFORM, Memory, PANEL_DIRECTORY, Property,
    lobby, word,
};
use crate::local_lobby::selector::StylePrompts;
use input_prompts::controls::Device;
use std::cell::RefCell;
mod contrast;
mod handedness;
#[cfg(test)]
mod tests;

const TRANSFORM: u32 = 0xd0;
const TRANSLATION: u32 = TRANSFORM + 0x50;
const GROUP_TRANSFORM: u32 = 0x50;
const CONTENT_LIFT_UNITS: f32 = 45.;
const GROUP_HEIGHT: u32 = GROUP_TRANSFORM + 0x58;

struct Content {
    group: Component,
    original_height: f32,
}

impl Content {
    fn bind(memory: &Memory<'_>, root: &Directory) -> Option<Self> {
        let group = root.component(memory, "all.grp", GROUP)?;
        let height = word(&memory.read::<4>(group.base.checked_add(GROUP_HEIGHT)?)?, 0)?;
        let original_height = f32::from_bits(height);
        original_height.is_finite().then_some(Self {
            group,
            original_height,
        })
    }

    fn lift(
        &self,
        memory: &Memory<'_>,
        guest: &impl Guest,
        write: &impl Fn(Property) -> bool,
        active: bool,
    ) -> Option<()> {
        self.group.validate(memory)?;
        let transform = self.group.base.checked_add(GROUP_TRANSFORM)?;
        let header = memory.read::<16>(transform)?;
        if word(&header, 0)? != 0xafc958
            || word(&header, 12)? != self.group.owner.checked_add(TRANSFORM)?
        {
            return None;
        }
        let height = if active {
            self.original_height + CONTENT_LIFT_UNITS
        } else {
            self.original_height
        };
        if !write(Property::new(
            self.group.base.checked_add(GROUP_HEIGHT)?,
            &height.to_be_bytes(),
        )) {
            return None;
        }
        guest.call(INVALIDATE_TRANSFORM, [transform.into(), 0, 0, 0])?;
        Some(())
    }
}

struct Panel {
    directory: Component,
    parent: Component,
    original: [f32; 3],
    current: [f32; 3],
}

impl Panel {
    fn bind(memory: &Memory<'_>, root: &Directory, seat: usize, address: u32) -> Option<Self> {
        let directory = root.component(memory, &format!("slot{seat}"), PANEL_DIRECTORY)?;
        if directory.base != address {
            return None;
        }
        let parent = root.component(memory, &format!("seldiff_{seat:02}.grp"), GROUP)?;
        let original = vector(&memory.read::<12>(address.checked_add(TRANSLATION)?)?, 0)?;
        Some(Self {
            directory,
            parent,
            original,
            current: original,
        })
    }

    fn read(&self, memory: &Memory<'_>) -> Option<[u8; 0x204]> {
        self.directory.validate(memory)?;
        self.parent.validate(memory)?;
        let bytes = memory.read::<0x204>(self.directory.base)?;
        if word(&bytes, 0xd0)? != 0xaf025c
            || word(&bytes, 0xdc)? != self.parent.base.checked_add(GROUP_TRANSFORM)?
        {
            return None;
        }
        Some(bytes)
    }

    fn position(&self, memory: &Memory<'_>, anchor: Option<f32>) -> Option<[f32; 3]> {
        let bytes = self.read(memory)?;
        let Some(center) = anchor else {
            return Some(self.original);
        };
        let camera = Camera::read(memory, word(&bytes, 0x200)?)?;
        let parent = memory.read::<4>(self.parent.base.checked_add(GROUP_TRANSFORM)?)?;
        if word(&parent, 0)? != 0xafc958 {
            return None;
        }
        // The panel is rotated relative to its parent. Use corresponding
        // local and world right vectors to preserve its authored height.
        let local_right = vector(&bytes, 0xf0)?;
        let world_right = vector(&bytes, 0x130)?;
        let origin = vector(&bytes, 0x160)?;
        let delta = camera.horizontal_offset(origin, world_right, center)?;
        let base = vector(&bytes, TRANSLATION as usize)?;
        // A second input poll can precede the renderer's world update.
        // Never add another displacement to a dirty transform.
        if bytes[0x170] != 0 || delta.abs() < 0.001 {
            return Some(self.current);
        }
        let position: [f32; 3] = std::array::from_fn(|i| base[i] + delta * local_right[i]);
        position.iter().all(|v| v.is_finite()).then_some(position)
    }

    fn place(
        &mut self,
        guest: &impl Guest,
        write: &impl Fn(Property) -> bool,
        position: [f32; 3],
    ) -> Option<()> {
        if position == self.current {
            return Some(());
        }
        let base = self.directory.base;
        let bytes = position.map(f32::to_be_bytes);
        if !write(Property::new(
            base.checked_add(TRANSLATION)?,
            bytes.as_flattened(),
        )) {
            return None;
        }
        self.current = position;
        guest.call(
            INVALIDATE_TRANSFORM,
            [base.checked_add(TRANSFORM)?.into(), 0, 0, 0],
        )?;
        Some(())
    }
}

struct Scene {
    handedness: [Option<handedness::Label>; 4],
    contrast: Option<contrast::CloudLighting>,
    screen: u32,
    content: Content,
    panels: [Panel; 4],
    anchors: Option<[Option<f32>; 4]>,
}

impl Scene {
    fn bind(memory: &Memory<'_>, screen: u32, addresses: [u32; 4]) -> Option<Self> {
        let owner = word(&memory.read::<0x270>(addresses[0])?, 0x26c)?;
        let root = Directory::read(memory, owner)?;
        let panel = |i| Panel::bind(memory, &root, i, addresses[i]);
        Some(Self {
            screen,
            handedness: addresses.map(|address| handedness::Label::bind(memory, address)),
            content: Content::bind(memory, &root)?,
            contrast: contrast::CloudLighting::bind(memory, addresses[0]),
            panels: [panel(0)?, panel(1)?, panel(2)?, panel(3)?],
            anchors: None,
        })
    }
    fn matches(&self, screen: u32, addresses: [u32; 4]) -> bool {
        self.screen == screen && self.panels.each_ref().map(|p| p.directory.base) == addresses
    }

    fn align(
        &mut self,
        memory: &Memory<'_>,
        guest: &impl Guest,
        write: &impl Fn(Property) -> bool,
        anchors: Option<[Option<f32>; 4]>,
    ) -> Option<()> {
        // The native camera continues moving during the entrance animation.
        // Validate the whole layout before touching any player.
        let mut positions = [[0.; 3]; 4];
        for (i, panel) in self.panels.iter().enumerate() {
            positions[i] = panel.position(memory, anchors.and_then(|a| a[i]))?;
        }
        let previous = self.panels.each_ref().map(|panel| panel.current);
        for (index, position) in positions.into_iter().enumerate() {
            if self.panels[index].place(guest, write, position).is_none() {
                for (panel, old) in self.panels[..=index].iter_mut().zip(previous) {
                    let _ = panel.place(guest, write, old);
                }
                return None;
            }
        }
        if self.anchors.is_some() != anchors.is_some()
            && self
                .content
                .lift(memory, guest, write, anchors.is_some())
                .is_none()
        {
            for (panel, old) in self.panels.iter_mut().zip(previous) {
                let _ = panel.place(guest, write, old);
            }
            return None;
        }
        if self.anchors.is_none()
            && anchors.is_some()
            && let Some(contrast) = &self.contrast
        {
            contrast.apply(memory, write, true);
        }
        if self.anchors != anchors && crate::local_lobby::trace_enabled() {
            eprintln!("[difficulty] aligned={}", anchors.is_some())
        }
        self.anchors = anchors;
        Some(())
    }
}

thread_local! {static ACTIVE:RefCell<Option<Scene>>=const{RefCell::new(None)};}

pub(in crate::menu) fn update(
    memory: &Memory<'_>,
    guest: &impl Guest,
    anchors: Option<[Option<f32>; 4]>,
    devices: [Option<Device>; 4],
    write: impl Fn(Property) -> bool,
) -> StylePrompts {
    ACTIVE.with_borrow_mut(|active| {
        if active.is_none() && anchors.is_none() {
            return StylePrompts::default();
        }
        let destination = anchors.and_then(|_| {
            let (_, screen, _) = active_screen(memory)?;
            Some((screen, lobby::difficulty_panels(memory, screen)?))
        });
        if let Some(scene) = active.as_mut()
            && !destination.is_some_and(|(screen, panels)| scene.matches(screen, panels))
        {
            // BackgroundDir can outlive the entire difficulty screen.
            if scene.anchors.is_some()
                && let Some(lighting) = scene.contrast.take()
            {
                lighting.apply(memory, &write, false);
            }
            if lobby::difficulty_panels(memory, scene.screen)
                .is_some_and(|panels| scene.matches(scene.screen, panels))
            {
                let _ = scene.align(memory, guest, &write, None);
                for label in scene.handedness.iter_mut().flatten() {
                    label.restore(memory, &write);
                }
            }
            *active = None;
        }
        let Some((screen, addresses)) = destination else {
            return StylePrompts::default();
        };
        if active.is_none() {
            *active = Scene::bind(memory, screen, addresses);
        }
        if active
            .as_mut()
            .and_then(|scene| scene.align(memory, guest, &write, anchors))
            .is_none()
        {
            static WARN: std::sync::Once = std::sync::Once::new();
            WARN.call_once(|| eprintln!("[difficulty] Could not bind native player panels"));
            if let Some(scene) = active.as_mut() {
                for label in scene.handedness.iter_mut().flatten() {
                    label.restore(memory, &write);
                }
            }
            return StylePrompts::default();
        }
        let Some(scene) = active.as_mut() else {
            return StylePrompts::default();
        };
        StylePrompts(std::array::from_fn(|seat| {
            scene.handedness[seat]
                .as_mut()?
                .update(memory, devices[seat], &write)
        }))
    })
}
