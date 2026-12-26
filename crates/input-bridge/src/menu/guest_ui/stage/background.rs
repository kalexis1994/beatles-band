//! Follow the panel camera to its owning BackgroundDir. Its dictionary is
//! larger than a menu's and must be read in bounded blocks.
use super::{Memory, word};
pub(super) const BACKGROUND_DIR: u32 = 0x00ae_0a60;
pub(super) const CAMERA: u32 = 0x00b0_41e8;
pub(super) const CAMERA_OBJECT: u32 = 0x00b0_4278;

pub(super) fn directory(memory: &Memory<'_>, panel: u32) -> Option<u32> {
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

pub(super) fn entries(memory: &Memory<'_>, directory: u32) -> Option<Vec<u8>> {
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

    Some(table)
}
