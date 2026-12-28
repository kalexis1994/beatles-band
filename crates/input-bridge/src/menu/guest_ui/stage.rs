//! Named components on the BLES00532 local matchmaking stage.
//! Resolve the complete set before changing any presentation property.
mod background;
#[cfg(test)]
mod control_header_tests;
pub(in crate::menu) mod difficulty;
mod lighting;
mod presentation;
mod role_effects;
mod seat_effects;
mod vocal_meters;
use super::{BAND_UI, BAND_UI_VTABLE, Memory, PANEL_DIRECTORY, lobby, word};
use crate::menu::dispatch::Guest;
use band_lobby::PerformanceRole;
use presentation::Presentation;
pub(in crate::menu) use presentation::{owns_instrument_label, prepare_draw};
use std::cell::{Cell, RefCell};
use std::time::Instant;

pub(super) const BUTTON: u32 = 0x00ac_7300;
pub(super) const LABEL: u32 = 0x00ab_ae48;
const GROUP: u32 = 0x00af_c868;
const TRANS_ANIM: u32 = 0x00b0_0c84;
const MATERIAL: u32 = 0x00b0_18b8;
const INVALIDATE_TRANSFORM: u32 = 0x0049_a228;
const LABEL_TEXT_SIZE: usize = 0x18c;

pub(in crate::menu) struct Property {
    address: u32,
    value: [u8; 12],
    len: usize,
}

impl Property {
    pub(in crate::menu) fn bytes(&self) -> (u32, &[u8]) {
        (self.address, &self.value[..self.len])
    }
    pub(super) fn new(address: u32, bytes: &[u8]) -> Self {
        let mut value = [0; 12];
        value[..bytes.len()].copy_from_slice(bytes);
        Self {
            address,
            value,
            len: bytes.len(),
        }
    }
}

pub(super) struct Directory {
    address: u32,
    entries: Vec<(String, u32)>,
}

impl Directory {
    pub(super) fn read(memory: &Memory<'_>, address: u32) -> Option<Self> {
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

    pub(super) fn component(
        &self,
        memory: &Memory<'_>,
        name: &str,
        kind: u32,
    ) -> Option<Component> {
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
pub(super) struct Component {
    pub(super) base: u32,
    owner: u32,
    kind: u32,
}

impl Component {
    fn layout(kind: u32) -> Option<(u32, u32)> {
        match kind {
            BUTTON => Some((0x1f8, 0xac745c)),
            vocal_meters::ARROW => Some((0x17c, 0xad5730)),
            LABEL => Some((0x238, 0xabafd0)),
            GROUP => Some((0x170, 0xafc9e0)),
            TRANS_ANIM => Some((0x54, 0xb00d28)),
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
    effects: role_effects::RoleEffects,
    source: Component,
    glyph: u32,
    original: [u8; 12],
    position: [u8; 12],
    text_size: [u8; 4],
    opacity: [u8; 4],
}

/// The heading belongs to the popup but the dots belong to its artwork
/// panel. Each draw carries its own component address and original value
/// across the native call so nested draws cannot overwrite the restore state.
pub(in crate::menu) fn control_header(
    memory: &Memory<'_>,
    directory: u32,
    active_panel: Option<u32>,
    restore: u64,
    write: impl Fn(Property) -> bool,
) -> Option<u64> {
    const MATERIAL_ALPHA: u32 = 0x3c;
    let panel = Directory::read(memory, directory)?;
    let original = (restore >> 32) as u32;
    let component = restore as u32;
    let is_popup = if restore == 0 {
        active_panel? == directory
    } else {
        original == 0
    };
    if is_popup {
        let header = panel.component(memory, "header.lbl", LABEL)?;
        let showing = header.base.checked_add(4)?;
        let [current] = memory.read(showing)?;
        let next = match (component, current) {
            (0, 1) => 0,
            (id, 0) if id == header.base => 1,
            _ => return None,
        };
        return write(Property::new(showing, &[next])).then_some(u64::from(header.base));
    }

    let dots = panel.component(memory, "options_top_dots.mat", MATERIAL)?;
    let alpha = dots.base.checked_add(MATERIAL_ALPHA)?;
    let current = u32::from_be_bytes(memory.read(alpha)?);
    let (saved, next) = match (restore, current) {
        (0, value) => (value, 0),
        (_, 0) if component == dots.base => (original, original),
        _ => return None,
    };
    let opacity = f32::from_bits(saved);
    if !(opacity > 0. && opacity <= 1.) {
        return None;
    }
    let token = (u64::from(saved) << 32) | u64::from(dots.base);
    write(Property::new(alpha, &next.to_be_bytes())).then_some(token)
}

struct Stage {
    meters: Option<vocal_meters::Meters>,
    meter_anchors: vocal_meters::Anchors,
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
            let expected_glyph = super::instrument_font::glyph(role, None);
            let role = match role {
                PerformanceRole::Guitar => "guitar",
                PerformanceRole::Bass => "bass",
                PerformanceRole::Drums => "drum",
                PerformanceRole::Vocals => "vocals",
            };
            let slot = Directory::read(memory, panels[index])?;
            for group in [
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
            let text_size = super::projection::scalar(&label, LABEL_TEXT_SIZE)?;
            if text_size <= 0.0 {
                return None;
            }
            // The icon and glow are siblings. Move their common pivot so
            // the native pulse keeps both centered in the role column.
            let effects = role_effects::RoleEffects::bind(memory, &slot, base)?;
            let original: [u8; 12] = memory.read(effects.transform().checked_add(0x50)?)?;
            let mut position = original;
            // Layout offsets are expressed in the slot's local design units.
            for (offset, shift) in [(0, (index as f32 - 1.5) * 47.), (8, 105.)] {
                let value = f32::from_bits(word(&original, offset)?) + shift;
                if !value.is_finite() {
                    return None;
                }
                position[offset..offset + 4].copy_from_slice(&value.to_be_bytes());
            }
            if bytes[0] != expected_glyph || bytes[1] != 0 {
                return None;
            }
            icons.push(Icon {
                label: base,
                effects,
                source,
                glyph,
                original,
                position,
                text_size: text_size.to_be_bytes(),
                opacity: label[0x1d0..0x1d4].try_into().ok()?,
            });
        }
        let meters = vocal_meters::Meters::bind(memory, panels);
        if meters.is_none() {
            eprintln!("[scene] Missing vocal indicators, preserving native microphone layout");
        }
        Some(Self {
            meters,
            meter_anchors: [None; 3],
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
}

#[derive(Default)]
struct StageState {
    local_quickplay: Cell<bool>,
    scene: RefCell<Option<Stage>>,
    dispatch: lighting::Dispatch,
}

thread_local! {static ACTIVE: StageState = StageState::default();}

pub(in crate::menu) fn owns_trigger(memory: &Memory<'_>, object: u32) -> bool {
    ACTIVE.with(|state| {
        if state.dispatch.owns(object) {
            return state.dispatch.suppress(object);
        }
        state.local_quickplay.get() && seat_effects::owned(memory, object) == Some(true)
    })
}

pub(in crate::menu) fn suppress_stage_animation(
    memory: &Memory<'_>,
    object: u32,
    message: u32,
) -> bool {
    ACTIVE.with(|state| {
        if state.dispatch.suppress_stop(memory, object, message) {
            return true;
        }
        let Ok(scene) = state.scene.try_borrow() else {
            return false;
        };
        let Some(stage) = scene.as_ref() else {
            return false;
        };
        stage.icons.iter().any(|icon| {
            icon.effects.owns(object)
                && icon.label.validate(memory).is_some()
                && icon.effects.validate(memory, icon.label).is_some()
                && lobby::slot_panels(memory, stage.screen) == Some(stage.panels)
                && role_effects::seat_request(memory, message) == Some(true)
        })
    })
}

pub(in crate::menu) fn update(
    memory: &Memory<'_>,
    guest: &impl Guest,
    feedback: Option<[crate::local_lobby::RoleFeedback; 4]>,
    meters: vocal_meters::Anchors,
    write: impl Fn(Property) -> bool,
) -> Option<[[f32; 2]; 4]> {
    ACTIVE.with(|state| state.local_quickplay.set(feedback.is_some()));
    let destination = if feedback.is_some() {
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
                let _ = stage.apply(memory, guest, &write, Presentation::Restore);
            }
            dispatch.clear();
            *active = None;
        }
        let (screen, panels) = destination?;
        let entering = active.is_none();
        if entering {
            *active = Stage::bind(memory, screen, panels);
            if active.is_none() {
                static WARN: std::sync::Once = std::sync::Once::new();
                WARN.call_once(|| {
                    eprintln!("[scene] Missing matchmaking components, preserving native stage")
                });
            }
        }
        let stage = active.as_mut()?;
        stage.meter_anchors = meters;
        let feedback = feedback?;
        for (icon, role) in stage.icons.iter_mut().zip(feedback) {
            icon.effects.ready = role.ready;
            if role.just_confirmed && role.ready {
                icon.label.validate(memory)?;
                icon.effects.validate(memory, icon.label)?;
                if icon.effects.play(guest).is_none() {
                    static WARN: std::sync::Once = std::sync::Once::new();
                    WARN.call_once(|| {
                        eprintln!("[scene] Could not start the role confirmation pulse")
                    });
                }
            }
        }
        if lighting::Lighting::synchronize(
            &mut stage.lighting,
            dispatch,
            memory,
            guest,
            panels[0],
            feedback.map(|role| role.ready),
        )
        .is_none()
        {
            static WARN: std::sync::Once = std::sync::Once::new();
            WARN.call_once(|| {
                eprintln!("[scene] Could not synchronize role lighting, retrying on next poll")
            });
        }
        // Establish the authored transforms before projecting the first
        // set of pointer anchors. Subsequent frames are prepared at draw.
        if entering {
            stage.apply(memory, guest, &write, Presentation::Selector(0.0))?;
        }
        stage.anchors(memory)
    })
}
