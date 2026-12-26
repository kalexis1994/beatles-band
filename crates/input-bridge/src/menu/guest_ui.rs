//! BLES00532 uses big-endian 32-bit pointers. Read from the pad callback on
//! the PPU thread. Only owned values cross into the shared desktop state.
use super::layout::Layout;
mod button_chain;
mod help_bar;
mod projection;

use projection::Camera;

pub(super) const BAND_UI: u32 = 0x00bc_1558;
const BAND_UI_VTABLE: u32 = 0x00ab_73d4;
const PANEL_DIRECTORY: u32 = 0x00af_00c8;

pub(super) struct Memory<'a>(pub &'a dyn Fn(u32, &mut [u8]) -> bool);

impl Memory<'_> {
    fn read<const N: usize>(&self, address: u32) -> Option<[u8; N]> {
        address.checked_add(N as u32)?;
        let mut buffer = [0; N];
        (address != 0 && (self.0)(address, &mut buffer)).then_some(buffer)
    }

    fn entries(&self, directory: &[u8]) -> Option<Vec<(u32, u32)>> {
        let slots = word(directory, 8)? as usize;
        if !(1..=1024).contains(&slots) {
            return None;
        }
        let mut table = vec![0; slots * 8];
        let address = word(directory, 4)?;
        if address == 0 || !(self.0)(address, &mut table) {
            return None;
        }
        Some(
            table
                .chunks_exact(8)
                .filter_map(|entry| {
                    let name = word(entry, 0)?;
                    let object = word(entry, 4)?;
                    (name != 0 && object != 0).then_some((name, object))
                })
                .collect(),
        )
    }
}

fn word(bytes: &[u8], offset: usize) -> Option<u32> {
    Some(u32::from_be_bytes(
        bytes.get(offset..offset + 4)?.try_into().ok()?,
    ))
}

pub(super) fn snapshot(memory: &Memory<'_>) -> Option<Layout> {
    let ui = memory.read::<124>(BAND_UI)?;
    if word(&ui, 0)? != BAND_UI_VTABLE || word(&ui, 4)? != 0 || word(&ui, 8)? != 0 {
        return None;
    }
    let screen = word(&ui, 0x20)?;
    let current = memory.read::<52>(screen)?;
    let panel = memory.read::<48>(word(&current, 0x30)?)?;
    if word(&panel, 0x24)? != 1 {
        return None;
    }
    let directory = word(&panel, 4)?;
    let active = memory.read::<0x204>(directory)?;
    if word(&active, 0)? != PANEL_DIRECTORY {
        return None;
    }
    let focus = word(&active, 0x1f4)?;
    if focus == 0 {
        return None;
    }
    let default_camera = word(&ui, 0x34)?;
    let local_camera = word(&active, 0x200)?;
    let camera = Camera::read(
        memory,
        if local_camera != 0 {
            local_camera
        } else {
            default_camera
        },
    )?;
    let rows = button_chain::read(memory, directory, &active, &camera)?;
    let selected = rows.iter().position(|row| row.id == focus)?;
    let prompts =
        help_bar::read(memory, word(&ui, 0x78)?, screen, default_camera).unwrap_or_default();
    Some(Layout {
        screen,
        directory,
        rows,
        selected,
        prompts,
    })
}

#[cfg(test)]
mod tests;
