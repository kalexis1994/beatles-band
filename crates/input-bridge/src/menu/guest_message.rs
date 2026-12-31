//! Temporary DataArray and result storage for synchronous UI calls.
//! A handler may retain its own array reference. Release our reference
//! through the native message destructor, even on failed dispatch.
use super::dispatch::Guest;

const INTERN_SYMBOL: u32 = 0x005c_e958;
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

/// Resolve a fixed name from the game's string table without sending a message.
#[cfg(all(windows, feature = "song-benchmark"))]
pub(super) fn symbol(guest: &impl Guest, name: u32) -> Option<u32> {
    let scratch = allocate(guest)?;
    let symbol = guest
        .call(INTERN_SYMBOL, [scratch.into(), name.into(), 0, 0])
        .and_then(|_| guest.word(scratch))
        .filter(|&value| value != 0);
    free(guest, scratch);
    symbol
}

pub(super) fn with_message(
    guest: &impl Guest,
    count: u16,
    name: u32,
    deliver: impl FnOnce(u32, u32, u32, u32) -> Option<()>,
) -> Option<()> {
    let scratch = allocate(guest)?;
    let mut result = None;
    if let Some(array) = allocate(guest) {
        if guest.initialize(scratch + 4, &array.to_be_bytes())
            && guest
                .call(CONSTRUCT_ARRAY, [array.into(), count.into(), 0, 0])
                .is_some()
        {
            result = (|| {
                guest.call(INTERN_SYMBOL, [scratch.into(), name.into(), 0, 0])?;
                let symbol = guest.word(scratch)?;
                let first_argument = guest.word(array)?.checked_add(8)?;
                if symbol == 0 || guest.word(array + 8)? != (u32::from(count) << 16 | 1) {
                    return None;
                }
                let output = scratch + 8;
                deliver(array, output, first_argument, symbol)?;
                // Assign a non-owning symbol to release any returned array.
                guest
                    .call(ASSIGN_NODE, [output.into(), first_argument.into(), 0, 0])
                    .map(|_| ())
            })();
            guest.call(RELEASE_MESSAGE, [scratch.into(), 0, 0, 0]);
        } else {
            free(guest, array);
        }
    }
    free(guest, scratch);
    result
}
