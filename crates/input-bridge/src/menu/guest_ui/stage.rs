//! Named components on the BLES00532 local matchmaking stage.
//! Resolve the complete set before changing any presentation property.
mod background;
pub(in crate::menu) mod difficulty;
mod lighting;
use super::{BAND_UI, BAND_UI_VTABLE, Memory, PANEL_DIRECTORY, lobby, word};
use crate::menu::dispatch::Guest;
use band_lobby::PerformanceRole;
use std::cell::RefCell;
use std::time::Instant;

const LABEL: u32 = 0x00ab_ae48;
const GROUP: u32 = 0x00af_c868;
const MATERIAL: u32 = 0x00b0_18b8;
const INVALIDATE_TRANSFORM: u32 = 0x0049_a228;
const SET_DISPLAY_TEXT: u32 = 0x0039_7470;

pub(in crate::menu) struct Property {
    address: u32,
    value: [u8; 12],
    len: usize,
}

impl Property {
    pub(in crate::menu) fn bytes(&self) -> (u32, &[u8]) {
        (self.address, &self.value[..self.len])
    }
    fn new(address: u32, bytes: &[u8]) -> Self {
        let mut value = [0; 12];
        value[..bytes.len()].copy_from_slice(bytes);
        Self {
            address,
            value,
            len: bytes.len(),
        }
    }
}

struct Directory {
    address: u32,
    entries: Vec<(String, u32)>,
}

impl Directory {
    fn read(memory: &Memory<'_>, address: u32) -> Option<Self> {
        let header = memory.read::<12>(address)?;
        if word(&header, 0)? != PANEL_DIRECTORY {
            return None;
        }
        let entries = memory
            .entries(&header)?
            .into_iter()
            .filter_map(|(name, object)| {
                let name = memory.read::<48>(name)?;
                let name = std::str::from_utf8(name.split(|b| *b == 0).next()?).ok()?;
                Some((name.to_owned(), object))
            })
            .collect();
        Some(Self { address, entries })
    }

    fn component(&self, memory: &Memory<'_>, name: &str, kind: u32) -> Option<Component> {
        let mut matches = self.entries.iter().filter(|(n, _)| n == name);
        let object = matches.next()?.1;
        if matches.next().is_some() {
            return None;
        }
        let base = object.checked_sub(Component::layout(kind)?.0)?;
        let component = Component {
            base,
            owner: self.address,
            kind,
        };
        component.validate(memory)?;
        Some(component)
    }
}

#[derive(Clone, Copy)]
struct Component {
    base: u32,
    owner: u32,
    kind: u32,
}

impl Component {
    fn layout(kind: u32) -> Option<(u32, u32)> {
        match kind {
            LABEL => Some((0x238, 0xabafd0)),
            GROUP => Some((0x170, 0xafc9e0)),
            PANEL_DIRECTORY => Some((0x250, 0xaf0334)),
            MATERIAL => Some((0, MATERIAL)),
            _ => None,
        }
    }

    fn validate(self, memory: &Memory<'_>) -> Option<()> {
        let (offset, vt) = Self::layout(self.kind)?;
        let object = self.base.checked_add(offset)?;
        let header = memory.read::<32>(object)?;
        (word(&header, 0)? == vt
            && word(&header, 12)? == object
            && word(&header, 28)? == self.owner
            && memory.read::<4>(self.base)? == self.kind.to_be_bytes())
        .then_some(())
    }
}

struct Icon {
    label: Component,
    source: Component,
    glyph: u32,
    original: [u8; 12],
    position: [u8; 12],
    opacity: [u8; 4],
}

struct Stage {
    lighting: Option<lighting::Lighting>,
    screen: u32,
    panels: [u32; 4],
    hidden: Vec<(Component, u32, u8)>,
    icons: Vec<Icon>,
    opened: Instant,
    root: u32,
}

impl Stage {
    fn bind(memory: &Memory<'_>, screen: u32, panels: [u32; 4]) -> Option<Self> {
        let panel = word(&memory.read::<52>(screen)?, 0x30)?;
        let root = Directory::read(memory, word(&memory.read::<8>(panel)?, 4)?)?;
        let mut hidden = Vec::new();
        let mut hide = |directory: &Directory, name: &str, kind| {
            let base = directory.component(memory, name, kind)?;
            let showing = base
                .base
                .checked_add(if kind == LABEL { 4 } else { 0x14 })?;
            let [value] = memory.read(showing)?;
            if value > 1 {
                return None;
            }
            hidden.push((base, showing, value));
            Some(())
        };
        hide(&root, "start_text.lbl", LABEL)?;
        hide(&root, "start_icon.lbl", LABEL)?;
        let mut icons = Vec::new();
        for (index, role) in PerformanceRole::ALL.into_iter().enumerate() {
            let role = match role {
                PerformanceRole::Guitar => "guitar",
                PerformanceRole::Bass => "bass",
                PerformanceRole::Drums => "drum",
                PerformanceRole::Vocals => "vocals",
            };
            let slot = Directory::read(memory, panels[index])?;
            for group in [
                "ready_glow.grp",
                "join.grp",
                "no_instrument.grp",
                "user_name_joined.grp",
                "user_name_list.grp",
                "bottom.grp",
            ] {
                hide(&slot, group, GROUP)?;
            }
            let base = slot.component(memory, "slot_instrument_icon.lbl", LABEL)?;
            let source = slot.component(memory, &format!("slot_inst_{role}.lbl"), LABEL)?;
            let glyph = word(&memory.read::<0x160>(source.base)?, 0x15c)?;
            let bytes = memory.read::<4>(glyph)?;
            let label = memory.read::<0x1d4>(base.base)?;
            let original: [u8; 12] = label[0x90..0x9c].try_into().ok()?;
            let mut position = original;
            // Layout offsets are expressed in the slot's local design units.
            for (offset, shift) in [(0, (index as f32 - 1.5) * 47.), (8, 105.)] {
                let value = f32::from_bits(word(&original, offset)?) + shift;
                if !value.is_finite() {
                    return None;
                }
                position[offset..offset + 4].copy_from_slice(&value.to_be_bytes());
            }
            if bytes[0] != role.as_bytes()[0].to_ascii_uppercase() || bytes[1] != 0 {
                return None;
            }
            icons.push(Icon {
                label: base,
                source,
                glyph,
                original,
                position,
                opacity: label[0x1d0..0x1d4].try_into().ok()?,
            });
        }
        Some(Self {
            lighting: None,
            screen,
            panels,
            hidden,
            icons,
            opened: Instant::now(),
            root: root.address,
        })
    }

    fn anchors(&self, memory: &Memory<'_>) -> Option<[[f32; 2]; 4]> {
        let directory = memory.read::<0x204>(self.root)?;
        let camera = super::Camera::read(memory, word(&directory, 0x200)?)?;
        let mut centers = [[0.; 2]; 4];
        for (center, icon) in centers.iter_mut().zip(&self.icons) {
            let label = memory.read::<0x100>(icon.label.base)?;
            *center = camera.track(&label, [0., 0.])?[0];
        }
        Some(centers)
    }

    fn apply(
        &self,
        memory: &Memory<'_>,
        guest: &impl Guest,
        write: &impl Fn(Property) -> bool,
        restore: bool,
    ) -> Option<()> {
        let set = |address, bytes: &[u8]| {
            let mut current = [0; 12];
            let value = &mut current[..bytes.len()];
            if !(memory.0)(address, value) {
                return None;
            }
            if value == bytes {
                return Some(false);
            }
            write(Property::new(address, bytes)).then_some(true)
        };
        let panel = word(&memory.read::<52>(self.screen)?, 0x30)?;
        if word(&memory.read::<8>(panel)?, 4)? != self.root {
            return None;
        }
        for (component, _, _) in &self.hidden {
            component.validate(memory)?;
        }
        for icon in &self.icons {
            icon.label.validate(memory)?;
            icon.source.validate(memory)?;
            if guest.word(icon.source.base + 0x15c)? != icon.glyph {
                return None;
            }
        }
        for &(_, address, old) in &self.hidden {
            set(address, &[if restore { old } else { 0 }])?;
        }
        for icon in &self.icons {
            let base = icon.label.base;
            let position = if restore {
                icon.original
            } else {
                icon.position
            };
            if set(base + 0x90, &position)? {
                guest.call(INVALIDATE_TRANSFORM, [(base + 0x40).into(), 0, 0, 0])?;
            }
            let opacity = if restore {
                icon.opacity
            } else {
                crate::local_lobby::fade(self.opened.elapsed()).to_be_bytes()
            };
            set(base + 0x1d0, &opacity)?;
            let current = guest.word(base + 0x15c)?;
            let source = if restore {
                guest.word(base + 0x230)?
            } else {
                icon.glyph
            };
            if source != 0 && memory.read::<2>(current)? != memory.read::<2>(source)? {
                guest.call(SET_DISPLAY_TEXT, [base.into(), source.into(), 1, 0])?;
            }
        }
        Some(())
    }
}

#[derive(Default)]
struct StageState {
    scene: RefCell<Option<Stage>>,
    dispatch: lighting::Dispatch,
}

thread_local! {static ACTIVE: StageState = StageState::default();}

pub(in crate::menu) fn owns_trigger(object: u32) -> bool {
    ACTIVE.with(|state| state.dispatch.suppress(object))
}

pub(in crate::menu) fn suppress_seat_stop(memory: &Memory<'_>, object: u32, message: u32) -> bool {
    ACTIVE.with(|state| state.dispatch.suppress_stop(memory, object, message))
}

pub(in crate::menu) fn update(
    memory: &Memory<'_>,
    guest: &impl Guest,
    ready: Option<[bool; 4]>,
    write: impl Fn(Property) -> bool,
) -> Option<[[f32; 2]; 4]> {
    let destination = if ready.is_some() {
        let ui = memory.read::<124>(BAND_UI)?;
        if word(&ui, 0) != Some(BAND_UI_VTABLE) {
            return None;
        }
        [0x20, 0x24]
            .into_iter()
            .filter_map(|offset| word(&ui, offset))
            .find_map(|screen| Some((screen, lobby::slot_panels(memory, screen)?)))
    } else {
        None
    };
    ACTIVE.with(|state| {
        let mut active = state.scene.borrow_mut();
        let dispatch = &state.dispatch;
        if let Some(stage) = active.as_mut()
            && Some((stage.screen, stage.panels)) != destination
        {
            if lobby::slot_panels(memory, stage.screen) == Some(stage.panels) {
                if let Some(lights) = &mut stage.lighting {
                    lights.release(dispatch, memory, guest, stage.panels[0]);
                }
                let _ = stage.apply(memory, guest, &write, true);
            }
            dispatch.clear();
            *active = None;
        }
        let (screen, panels) = destination?;
        if active.is_none() {
            *active = Stage::bind(memory, screen, panels);
            if active.is_none() {
                static WARN: std::sync::Once = std::sync::Once::new();
                WARN.call_once(|| {
                    eprintln!("[scene] Missing matchmaking components, preserving native stage")
                });
            }
        }
        let stage = active.as_mut()?;
        if lighting::Lighting::synchronize(
            &mut stage.lighting,
            dispatch,
            memory,
            guest,
            panels[0],
            ready?,
        )
        .is_none()
        {
            static WARN: std::sync::Once = std::sync::Once::new();
            WARN.call_once(|| {
                eprintln!("[scene] Could not synchronize role lighting, retrying on next poll")
            });
        }
        stage.apply(memory, guest, &write, false)?;
        stage.anchors(memory)
    })
}
