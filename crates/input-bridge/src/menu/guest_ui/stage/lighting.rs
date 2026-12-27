//! Route the eight native background animations by role instead of seat.
//! Resolve the whole set before taking ownership of any of them.
mod curves;
mod dispatch;
use super::{Guest, Memory, background, word};
pub(super) use dispatch::Dispatch;
#[cfg(test)]
mod tests;

#[cfg(test)]
use super::background::{BACKGROUND_DIR, CAMERA, CAMERA_OBJECT};
pub(super) const UI_TRIGGER: u32 = 0x00af_68b0;
const TRIGGER: u32 = 0x003b_d990;
const STOP_ANIMATION: u32 = 0x0040_e9b0;
const COLUMNS: usize = 4;

pub(super) struct Lighting {
    directory: u32,
    triggers: [[u32; 2]; COLUMNS],
    curves: [[u32; 2]; COLUMNS],
    lit: [Option<bool>; COLUMNS],
}

impl Lighting {
    pub(super) fn bind(memory: &Memory<'_>, panel: u32) -> Option<Self> {
        Self::from_directory(memory, background::directory(memory, panel)?)
    }

    pub(super) fn from_directory(memory: &Memory<'_>, directory: u32) -> Option<Self> {
        if word(&memory.read::<4>(directory)?, 0)? != background::BACKGROUND_DIR {
            return None;
        }
        let table = background::entries(memory, directory)?;
        let mut triggers = [[0; 2]; COLUMNS];
        for entry in table.as_chunks::<8>().0 {
            let Some(name) = memory.read::<20>(word(entry, 0)?) else {
                continue;
            };
            let Some(suffix) = name.strip_prefix(b"match_slot0") else {
                continue;
            };
            let column = suffix[0].checked_sub(b'1')? as usize;
            let direction = if suffix[1..].starts_with(b".trg\0") {
                1
            } else if suffix[1..].starts_with(b"R.trg\0") {
                0
            } else {
                continue;
            };
            let address = word(entry, 4)?;
            if triggers.iter().flatten().any(|&id| id == address) {
                return None;
            }
            let slot = &mut triggers.get_mut(column)?[direction];
            if *slot != 0 {
                return None;
            }
            *slot = address;
        }
        let curves = curves::resolve(memory, directory, &triggers)?;
        Some(Self {
            directory,
            triggers,
            curves,
            lit: [Some(false); COLUMNS],
        })
    }

    pub(super) fn contains_trigger(&self, object: u32) -> bool {
        self.triggers.iter().flatten().any(|&id| id == object)
    }

    fn valid(&self, memory: &Memory<'_>, panel: u32) -> bool {
        background::directory(memory, panel) == Some(self.directory)
            && curves::resolve(memory, self.directory, &self.triggers) == Some(self.curves)
    }

    /// A late camera or a replaced directory can invalidate a binding for
    /// one poll. Retry discovery without replaying already applied changes.
    pub(super) fn synchronize(
        binding: &mut Option<Self>,
        dispatch: &Dispatch,
        memory: &Memory<'_>,
        guest: &impl Guest,
        panel: u32,
        ready: [bool; COLUMNS],
    ) -> Option<()> {
        if !binding
            .as_ref()
            .is_some_and(|lights| lights.valid(memory, panel))
        {
            dispatch.clear();
            *binding = Some(Self::bind(memory, panel)?);
        }
        let lights = binding.as_mut()?;
        dispatch.bind(lights.triggers, lights.curves);
        lights.apply(dispatch, guest, ready)
    }

    pub(super) fn release(
        &mut self,
        dispatch: &Dispatch,
        memory: &Memory<'_>,
        guest: &impl Guest,
        panel: u32,
    ) {
        if self.valid(memory, panel) {
            let _ = self.apply(dispatch, guest, [false; COLUMNS]);
        }
    }

    fn apply(
        &mut self,
        dispatch: &Dispatch,
        guest: &impl Guest,
        ready: [bool; COLUMNS],
    ) -> Option<()> {
        for (column, lit) in ready.into_iter().enumerate() {
            if self.lit[column] == Some(lit) {
                continue;
            }
            // Match the original script's stop/play pair, using the same
            // role for both operations even when admission changed seats.
            let opposite = self.curves[column][usize::from(!lit)];
            guest.call(STOP_ANIMATION, [opposite.into(), 0, 0, 0])?;
            self.lit[column] = None;
            let trigger = self.triggers[column][usize::from(lit)];
            // On a rejected call retain ownership and leave only this
            // transition pending for the next poll.
            dispatch.play(guest, trigger)?;
            self.lit[column] = Some(lit);
            if crate::local_lobby::trace_enabled() {
                eprintln!("[lighting] column={column} ready={lit}");
            }
        }
        Some(())
    }
}
