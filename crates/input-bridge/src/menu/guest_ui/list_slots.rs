//! A BandList recycles label widgets. Resolve each display slot back to its
//! logical position. Discard the extra slot reserved for the scroll animation.
use super::super::layout::{ListWindow, Target};
use super::{Camera, Memory, word};
pub(super) const BAND_LIST: u32 = 0x00ac_af68;
const LABEL_WIDGET: u32 = 0x00af_4ae0;
const LABEL_SLOT: u32 = 0x00af_4ba0;
const BAND_LABEL: u32 = 0x00ab_ae48;
const STATE: u32 = 0x194;

fn pointers(memory: &Memory<'_>, object: &[u8], offset: usize, limit: u32) -> Option<Vec<u32>> {
    let begin = word(object, offset)?;
    let size = word(object, offset + 4)?.checked_sub(begin)?;
    if begin == 0
        || size == 0
        || size > limit * 4
        || size % 4 != 0
        || begin.checked_add(size)? > word(object, offset + 8)?
    {
        return None;
    }
    let mut data = vec![0; size as usize];
    if !(memory.0)(begin, &mut data) {
        return None;
    }
    data.as_chunks::<4>()
        .0
        .iter()
        .map(|item| word(item, 0))
        .collect()
}

fn label_target(
    memory: &Memory<'_>,
    camera: &Camera,
    widget: u32,
    slot: u32,
    id: u32,
) -> Option<Target> {
    let entry = memory.read::<12>(slot)?;
    if word(&entry, 0)? != LABEL_SLOT || word(&entry, 4)? != widget {
        return None;
    }
    let label = memory.read::<0x15c>(word(&entry, 8)?)?;
    if word(&label, 0)? != BAND_LABEL || label[4] != 1 || word(&label, 0x158)? == 0 {
        return None;
    }
    camera.list_label(memory, id, &label)
}

pub(super) fn read(
    memory: &Memory<'_>,
    camera: &Camera,
    directory: u32,
    component: u32,
    count: &dyn Fn(u32) -> Option<u32>,
) -> Option<(Vec<Target>, u32, ListWindow)> {
    let list = memory.read::<0x2cc>(component)?;
    if word(&list, 0)? != BAND_LIST
        || list[4] != 1
        || word(&list, 0x100)? != 1
        || word(&list, 0x2c8)? != directory
    {
        return None;
    }
    let state = &list[STATE as usize..];
    let slots = word(state, 4)?;
    let first = word(state, 0x2c)?;
    let destination = word(state, 0x30)?;
    let selected_slot = word(state, 0x34)?;
    let provider = word(state, 0x1c)?;
    // Fixed windows only. Circular or padded lists have a different
    // slot-to-index mapping. Never activate a recycled row mid-scroll.
    if state[0] != 0 || state[0x10] != 0 || !(1..=64).contains(&slots) || selected_slot >= slots {
        return None;
    }
    let table = u32::from_be_bytes(memory.read(provider)?);
    if !(0x00ab_0000..0x00b3_0000).contains(&table) || table % 4 != 0 {
        return None;
    }
    let count = count(component.checked_add(STATE)?)?;
    let selected = destination.checked_add(selected_slot)?;
    if count > i32::MAX as u32 || first >= count || selected >= count {
        return None;
    }
    let window = ListWindow {
        component,
        provider,
        first,
        destination,
        count,
        slots,
    };
    if destination != first {
        // Preserve the requested logical index but expose no recycled cells.
        return Some((Vec::new(), selected, window));
    }
    let displayed = slots.min(count - first);
    let mut rows: Vec<Option<Target>> = vec![None; displayed as usize];
    for address in pointers(memory, &list, 0x188, 32)? {
        let Some(widget) = memory.read::<0x5c>(address) else {
            continue;
        };
        if word(&widget, 0)? != LABEL_WIDGET || word(&widget, 0x4c)? != component {
            continue;
        }
        let Some(entries) = pointers(memory, &widget, 0x50, slots + 1) else {
            continue;
        };
        if entries.len() < displayed as usize {
            continue;
        }
        for (slot, (cell, row)) in entries.into_iter().zip(&mut rows).enumerate() {
            if let Some(target) = label_target(memory, camera, address, cell, first + slot as u32) {
                *row = Some(match *row {
                    Some(mut existing) => {
                        existing.bounds = existing.bounds.union(target.bounds);
                        existing
                    }
                    None => target,
                });
            }
        }
    }
    let rows: Vec<_> = rows.into_iter().flatten().collect();
    if rows.is_empty() {
        return None;
    }
    Some((rows, selected, window))
}
