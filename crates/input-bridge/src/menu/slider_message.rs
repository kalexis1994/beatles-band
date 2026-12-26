//! UISlider::SetCurrent changes only the index. Deliver component_scroll
//! to BandUI in the same poll so the audio script sees the final value.
use super::BAND_UI;
use super::dispatch::Guest;

const SET_CURRENT: u32 = 0x003b_b020;
const HANDLE: u32 = 0x000c_76e0;
const INTERN_SYMBOL: u32 = 0x005c_e958;
const COMPONENT_SCROLL: u32 = 0x00a5_2e68;
const ALLOCATE: u32 = 0x005c_bc18;
const FREE: u32 = 0x005c_bd90;
const CONSTRUCT_ARRAY: u32 = 0x0057_62f8;
const RELEASE_MESSAGE: u32 = 0x007d_2640;
const ASSIGN_NODE: u32 = 0x0058_72c0;

fn allocate(guest: &impl Guest) -> Option<u32> {
    let address = guest.call(ALLOCATE, [16, 16, 0, 0])?;
    ((0x1000_0000..=0x1fff_fff0).contains(&address) && address.is_multiple_of(4)).then_some(address)
}

fn free(guest: &impl Guest, block: u32) {
    guest.call(FREE, [16, block.into(), 0, 0]);
}

// The first node stays empty. The remaining three hold a Symbol and
// two Hmx::Object references. Neither type owns a DataArray reference.
fn payload(symbol: u32, object: u32, player: u32) -> [u8; 24] {
    let mut bytes = [0; 24];
    for (field, value) in bytes
        .chunks_exact_mut(4)
        .zip([symbol, 5, object, 4, player, 4])
    {
        field.copy_from_slice(&value.to_be_bytes());
    }
    bytes
}

pub(super) fn seek(guest: &impl Guest, component: u32, player: u32, target: u32) {
    let Some(scratch) = allocate(guest) else {
        return;
    };
    // Scratch holds the temporary message header and the return DataNode.
    // The guest's message destructor drops our array reference. A handler
    // may retain its own. Free only unconstructed storage directly.
    if let Some(array) = allocate(guest) {
        if guest.initialize(scratch + 4, &array.to_be_bytes())
            && guest
                .call(CONSTRUCT_ARRAY, [array.into(), 4, 0, 0])
                .is_some()
        {
            deliver(guest, scratch, array, player, component, target);
            guest.call(RELEASE_MESSAGE, [scratch.into(), 0, 0, 0]);
        } else {
            free(guest, array);
        }
    }
    free(guest, scratch);
}

fn deliver(
    guest: &impl Guest,
    scratch: u32,
    array: u32,
    player: u32,
    component: u32,
    target: u32,
) -> Option<()> {
    let object = component.checked_add(0x15c)?;
    guest.call(
        INTERN_SYMBOL,
        [scratch.into(), COMPONENT_SCROLL.into(), 0, 0],
    )?;
    let symbol = guest.word(scratch)?;
    let nodes = guest.word(array)?;
    let first_argument = nodes.checked_add(8)?;
    // A fresh DataArray packs its length and reference count into one word.
    const FOUR_NODES_ONE_OWNER: u32 = 0x0004_0001;
    if symbol == 0
        || guest.word(array + 8)? != FOUR_NODES_ONE_OWNER
        || !guest.initialize(first_argument, &payload(symbol, object, player))
    {
        return None;
    }
    let previous = guest.word(component.checked_add(0x150)?)?;
    guest.call(SET_CURRENT, [component.into(), target.into(), 0, 0])?;
    let result = scratch + 8;
    if guest
        .call(HANDLE, [result.into(), BAND_UI.into(), array.into(), 0])
        .is_none()
    {
        // The checked adapter reports failure only before dispatch.
        guest.call(SET_CURRENT, [component.into(), previous.into(), 0, 0]);
        return None;
    }
    // Assigning a non-owning symbol releases any array returned by Handle.
    guest
        .call(ASSIGN_NODE, [result.into(), first_argument.into(), 0, 0])
        .map(|_| ())
}
