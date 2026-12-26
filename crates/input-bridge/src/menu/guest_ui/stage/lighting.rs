//! Route the eight native background animations by role instead of seat.
//! Resolve the whole set before taking ownership of any of them.
use super::{Guest, Memory, word};
#[cfg(test)]
mod tests;

const BACKGROUND_DIR: u32 = 0x00ae_0a60;
const CAMERA: u32 = 0x00b0_41e8;
const CAMERA_OBJECT: u32 = 0x00b0_4278;
const UI_TRIGGER: u32 = 0x00af_68b0;
const TRIGGER: u32 = 0x003b_d990;
const COLUMNS: usize = 4;

pub(super) struct Lighting {
    directory: u32,
    triggers: [[u32; 2]; COLUMNS],
    lit: [bool; COLUMNS],
}

fn background(memory: &Memory<'_>, panel: u32) -> Option<u32> {
    // The slot and BackgroundDir share the active scene camera.
    let camera = word(&memory.read::<0x204>(panel)?, 0x200)?;
    let header = memory.read::<0x360>(camera)?;
    if word(&header, 0)? != CAMERA
        || word(&header, 0x340)? != CAMERA_OBJECT
        || word(&header, 0x34c)? != camera.checked_add(0x340)?
    {
        return None;
    }
    let directory = word(&header, 0x35c)?;
    let owner = memory.read::<0x204>(directory)?;
    (word(&owner, 0)? == BACKGROUND_DIR && word(&owner, 0x200)? == camera).then_some(directory)
}

fn validate_triggers(
    memory: &Memory<'_>,
    directory: u32,
    triggers: &[[u32; 2]; COLUMNS],
) -> Option<()> {
    for &address in triggers.iter().flatten() {
        let header = memory.read::<32>(address)?;
        if word(&header, 0)? != UI_TRIGGER
            || word(&header, 12)? != address
            || word(&header, 28)? != directory
        {
            return None;
        }
    }
    Some(())
}

impl Lighting {
    pub(super) fn bind(memory: &Memory<'_>, panel: u32) -> Option<Self> {
        let directory = background(memory, panel)?;
        let header = memory.read::<12>(directory)?;
        let count = word(&header, 8)?;
        if !(1..=4096).contains(&count) {
            return None;
        }
        let mut table = vec![0u8; count as usize * 8];
        let mut address = word(&header, 4)?;
        for block in table.chunks_mut(8192) {
            if !(memory.0)(address, block) {
                return None;
            }
            address = address.checked_add(block.len() as u32)?;
        }
        let mut triggers = [[0; 2]; COLUMNS];
        for entry in table.chunks_exact(8) {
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
            let slot = &mut triggers.get_mut(column)?[direction];
            if *slot != 0 {
                return None;
            }
            *slot = word(entry, 4)?;
        }
        validate_triggers(memory, directory, &triggers)?;
        Some(Self {
            directory,
            triggers,
            lit: [false; COLUMNS],
        })
    }

    pub(super) fn owns(&self, object: u32) -> bool {
        self.triggers
            .iter()
            .flatten()
            .any(|&address| address == object)
    }

    pub(super) fn update(
        &mut self,
        memory: &Memory<'_>,
        guest: &impl Guest,
        panel: u32,
        ready: [bool; COLUMNS],
    ) -> Option<()> {
        if background(memory, panel)? != self.directory {
            return None;
        }
        validate_triggers(memory, self.directory, &self.triggers)?;
        for (column, lit) in ready.into_iter().enumerate() {
            if self.lit[column] == lit {
                continue;
            }
            let trigger = self.triggers[column][usize::from(lit)];
            guest.call(TRIGGER, [trigger.into(), 0, 0, 0])?;
            self.lit[column] = lit;
            if crate::local_lobby::trace_enabled() {
                eprintln!("[lighting] column={column} ready={lit}");
            }
        }
        Some(())
    }
}
