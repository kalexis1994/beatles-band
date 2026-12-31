//! Center each extended list around its original set of buttons.
//! The popup also hosts Extras, so these offsets belong to one binding only.
use super::{Binding, NATIVE_ROWS};
use crate::menu::{dispatch::Guest, guest_ui::stage::Property};

const INVALIDATE_TRANSFORM: u32 = 0x0049_a228;
const HEIGHT: u32 = 0x98;

#[derive(Clone, Copy)]
struct Height {
    original: f32,
    applied: f32,
}

#[derive(Default)]
pub(in super::super) struct Placement {
    heights: [Option<Height>; NATIVE_ROWS],
}

impl Placement {
    /// Only called for a freshly verified Options binding. If the game has
    /// recomputed a transform, use its new local height as the baseline.
    pub(in super::super) fn center(
        &mut self,
        binding: Binding,
        guest: &impl Guest,
        write: &impl Fn(Property) -> bool,
        extra_rows: usize,
    ) -> Option<bool> {
        // Game Settings pairs native captions with independent check marks
        // and a leaderboard selector. Preserve their authored alignment.
        if binding.game_options {
            return Some(false);
        }
        let mut original = [0.; NATIVE_ROWS];
        let buttons = binding.active_buttons();
        for (index, base) in buttons.iter().enumerate() {
            let height = f32::from_bits(guest.word(base.checked_add(HEIGHT)?)?);
            original[index] = self.heights[index]
                .filter(|saved| saved.applied == height)
                .map_or(height, |saved| saved.original);
        }
        let pitch = original[buttons.len() - 2] - original[buttons.len() - 1];
        let shift = pitch * extra_rows as f32 * 0.5;
        if pitch.abs() <= f32::EPSILON || !original.iter().all(|z| (z + shift).is_finite()) {
            return None;
        }
        let mut changed = false;
        for (index, &base) in buttons.iter().enumerate() {
            let applied = original[index] + shift;
            let address = base.checked_add(HEIGHT)?;
            if guest.word(address)? == applied.to_bits() {
                continue;
            }
            if !write(Property::new(address, &applied.to_be_bytes())) {
                return None;
            }
            self.heights[index] = Some(Height {
                original: original[index],
                applied,
            });
            guest.call(INVALIDATE_TRANSFORM, [(base + 0x40).into(), 0, 0, 0])?;
            changed = true;
        }
        Some(changed)
    }

    pub(in super::super) fn restore(
        self,
        binding: Binding,
        guest: &impl Guest,
        write: &impl Fn(Property) -> bool,
    ) {
        for (&base, saved) in binding.active_buttons().iter().zip(self.heights) {
            let Some(saved) = saved else { continue };
            if saved.applied == saved.original
                || guest.word(base) != Some(0xac7300)
                || guest.word(base + 0x214) != Some(binding.directory)
                || guest.word(base + 0x4c) != Some(binding.parent)
                || guest.word(base + 0x40) != Some(0xac73a4)
                || guest.word(base + HEIGHT) != Some(saved.applied.to_bits())
            {
                continue;
            }
            if write(Property::new(base + HEIGHT, &saved.original.to_be_bytes())) {
                guest.call(INVALIDATE_TRANSFORM, [(base + 0x40).into(), 0, 0, 0]);
            }
        }
    }
}
