//! The seat script asks for the same animation on join and leave. The
//! selector instead starts the original curve on a confirmed role edge.
use super::{Component, Directory, GROUP, Guest, Memory, TRANS_ANIM, word};
use crate::menu::guest_message;

const GROUP_TRANSFORM: u32 = 0x50;
const ANIMATE: u32 = 0x00a5_4a08;
const ON_ANIMATE: u32 = 0x0040_fd80;
const SYMBOL: u32 = 5;

pub(super) struct RoleEffects {
    group: Component,
    single_icon: Component,
    animation: Component,
    glow: Component,
    original_glow: u8,
    pub(super) ready: bool,
}

impl RoleEffects {
    pub(super) fn bind(memory: &Memory<'_>, slot: &Directory, label: Component) -> Option<Self> {
        let glow = slot.component(memory, "ready_glow.grp", GROUP)?;
        let [original_glow] = memory.read(glow.base.checked_add(0x14)?)?;
        if original_glow > 1 {
            return None;
        }
        let effects = Self {
            group: slot.component(memory, "button_pulse_DO_NOT_HIDE.grp", GROUP)?,
            single_icon: slot.component(memory, "slot_single_inst_icon.grp", GROUP)?,
            animation: slot.component(memory, "button_pulse.tnm", TRANS_ANIM)?,
            glow,
            original_glow,
            ready: false,
        };
        effects.validate(memory, label)?;
        Some(effects)
    }

    pub(super) fn transform(&self) -> u32 {
        // Component validation covers the entire prefix up to Hmx::Object.
        self.group.base + GROUP_TRANSFORM
    }

    pub(super) fn validate(&self, memory: &Memory<'_>, label: Component) -> Option<()> {
        for component in [self.group, self.single_icon, self.glow, self.animation] {
            component.validate(memory)?;
        }
        let parent = |transform: u32| {
            memory
                .read::<4>(transform.checked_add(0x0c)?)
                .map(u32::from_be_bytes)
        };
        let child = self.single_icon.base + GROUP_TRANSFORM;
        let track = memory.read::<0x1c>(self.animation.base)?;
        (parent(label.base.checked_add(0x40)?)? == child
            && parent(self.glow.base + GROUP_TRANSFORM)? == child
            && parent(child)? == self.transform()
            && word(&track, 0x14)? == self.transform()
            && word(&track, 0x18)? == self.group.base + Component::layout(GROUP)?.0
            && memory.read::<4>(self.transform())? == 0x00af_c958u32.to_be_bytes())
        .then_some(())
    }

    pub(super) fn glow(&self, restore: bool) -> (u32, u8) {
        let visible = if restore {
            self.original_glow
        } else {
            u8::from(self.ready)
        };
        (self.glow.base + 0x14, visible)
    }

    pub(super) fn owns(&self, object: u32) -> bool {
        self.animation.base.checked_add(0x54) == Some(object)
    }

    pub(super) fn play(&self, guest: &impl Guest) -> Option<()> {
        // Invoke RndAnimatable::OnAnimate directly with no optional arguments.
        // The game owns time, interpolation and the lifetime of the animation.
        guest_message::with_message(guest, 2, ANIMATE, |array, result, node, symbol| {
            if !guest.initialize(node, &symbol.to_be_bytes())
                || !guest.initialize(node.checked_add(4)?, &SYMBOL.to_be_bytes())
            {
                return None;
            }
            guest
                .call(
                    ON_ANIMATE,
                    [result.into(), self.animation.base.into(), array.into(), 0],
                )
                .map(|_| ())
        })
    }
}

pub(super) fn seat_request(memory: &Memory<'_>, message: u32) -> Option<bool> {
    let header = memory.read::<12>(message)?;
    if word(&header, 8)? >> 16 != 2 {
        return Some(false);
    }
    let nodes = memory.read::<16>(word(&header, 0)?)?;
    Some(
        word(&nodes, 4)? == SYMBOL
            && word(&nodes, 12)? == SYMBOL
            && memory.read::<17>(word(&nodes, 0)?)? == *b"button_pulse.tnm\0"
            && memory.read::<8>(word(&nodes, 8)?)? == *b"animate\0",
    )
}
