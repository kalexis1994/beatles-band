//! Native seat scripts can rewrite visibility, instrument labels and opacity
//! after the pad poll. Commit presentation at the root panel's draw boundary,
//! before PanelDir traverses any of the four slot directories.
use super::{
    ACTIVE, Guest, INVALIDATE_TRANSFORM, LABEL_TEXT_SIZE, Memory, Property, Stage, lobby, word,
};
use crate::local_lobby::fade;
#[cfg(test)]
mod tests;

const SET_DISPLAY_TEXT: u32 = 0x0039_7470;

pub(super) enum Presentation {
    Selector(f32),
    Restore,
}

/// BandLabel queues text changes separately from rendering. Let the
/// selector supply the role glyph before any seat animation can start.
pub(in crate::menu) fn owns_instrument_label(memory: &Memory<'_>, label: u32) -> bool {
    ACTIVE.with(|state| {
        let Ok(scene) = state.scene.try_borrow() else {
            return false;
        };
        let Some(stage) = scene.as_ref() else {
            return false;
        };
        stage.icons.iter().any(|icon| {
            icon.label.base == label
                && icon.label.validate(memory).is_some()
                && icon.source.validate(memory).is_some()
                && lobby::slot_panels(memory, stage.screen) == Some(stage.panels)
        })
    })
}

pub(in crate::menu) fn prepare_draw(
    directory: u32,
    memory: &Memory<'_>,
    guest: &impl Guest,
    write: impl Fn(Property) -> bool,
) {
    ACTIVE.with(|state| {
        // A synchronous guest call can dispatch another panel. Avoid
        // re-entering a scene that is being bound, drawn or released.
        let Ok(mut scene) = state.scene.try_borrow_mut() else {
            return;
        };
        let Some(stage) = scene.as_mut().filter(|stage| stage.root == directory) else {
            return;
        };
        if lobby::slot_panels(memory, stage.screen) != Some(stage.panels)
            || stage
                .apply(
                    memory,
                    guest,
                    &write,
                    Presentation::Selector(fade(stage.opened.elapsed())),
                )
                .is_none()
        {
            static WARN: std::sync::Once = std::sync::Once::new();
            WARN.call_once(|| {
                eprintln!("[scene] Could not prepare the matchmaking panel for drawing")
            });
        }
    });
}

impl Stage {
    pub(super) fn apply(
        &self,
        memory: &Memory<'_>,
        guest: &impl Guest,
        write: &impl Fn(Property) -> bool,
        presentation: Presentation,
    ) -> Option<()> {
        let restore = matches!(presentation, Presentation::Restore);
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
            icon.effects.validate(memory, icon.label)?;
            icon.source.validate(memory)?;
            if guest.word(icon.source.base + 0x15c)? != icon.glyph {
                return None;
            }
        }
        for &(_, address, old) in &self.hidden {
            set(address, &[if restore { old } else { 0 }])?;
        }
        if let Some(meters) = &self.meters {
            let anchors = (!restore).then_some(self.meter_anchors);
            if meters
                .apply(memory, guest, &set, self.root, anchors)
                .is_none()
            {
                static WARN: std::sync::Once = std::sync::Once::new();
                WARN.call_once(|| {
                    eprintln!("[scene] Could not update the native microphone indicators")
                });
            }
        }
        for icon in &self.icons {
            let base = icon.label.base;
            let (glow, visible) = icon.effects.glow(restore);
            set(glow, &[visible])?;
            let transform = icon.effects.transform();
            let position = if restore {
                icon.original
            } else {
                icon.position
            };
            if set(transform + 0x50, &position)? {
                guest.call(INVALIDATE_TRANSFORM, [transform.into(), 0, 0, 0])?;
            }
            let opacity = match presentation {
                Presentation::Restore => icon.opacity,
                Presentation::Selector(opacity) => opacity.to_be_bytes(),
            };
            set(base + 0x1d0, &opacity)?;
            let current = guest.word(base + 0x15c)?;
            let source = if restore {
                guest.word(base + 0x230)?
            } else {
                icon.glyph
            };
            // Native seat changes animate the label's font size independently
            // of its transform. SetDisplayText also rebuilds the child RndText
            // from the label, even when the role glyph itself is unchanged.
            let resized = set(base + LABEL_TEXT_SIZE as u32, &icon.text_size)?;
            if source != 0 && (resized || memory.read::<2>(current)? != memory.read::<2>(source)?) {
                guest.call(SET_DISPLAY_TEXT, [base.into(), source.into(), 1, 0])?;
            }
        }
        Some(())
    }
}
