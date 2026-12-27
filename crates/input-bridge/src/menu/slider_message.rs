//! UISlider::SetCurrent changes only the index. Deliver component_scroll
//! to BandUI in the same poll so the audio script sees the final value.
use super::BAND_UI;
use super::dispatch::Guest;

const SET_CURRENT: u32 = 0x003b_b020;
const HANDLE: u32 = 0x000c_76e0;
const COMPONENT_SCROLL: u32 = 0x00a5_2e68;

// The first node stays empty. The remaining three hold a Symbol and
// two Hmx::Object references. Neither type owns a DataArray reference.
fn payload(symbol: u32, object: u32, player: u32) -> [u8; 24] {
    let mut bytes = [0; 24];
    for (field, value) in bytes
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip([symbol, 5, object, 4, player, 4])
    {
        field.copy_from_slice(&value.to_be_bytes());
    }
    bytes
}

pub(super) fn seek(guest: &impl Guest, component: u32, player: u32, target: u32) {
    let _ = super::guest_message::with_message(
        guest,
        4,
        COMPONENT_SCROLL,
        |array, result, first_argument, symbol| {
            let object = component.checked_add(0x15c)?;
            if !guest.initialize(first_argument, &payload(symbol, object, player)) {
                return None;
            }
            let previous = guest.word(component.checked_add(0x150)?)?;
            guest.call(SET_CURRENT, [component.into(), target.into(), 0, 0])?;
            if guest
                .call(HANDLE, [result.into(), BAND_UI.into(), array.into(), 0])
                .is_none()
            {
                // The checked adapter reports failure only before dispatch.
                guest.call(SET_CURRENT, [component.into(), previous.into(), 0, 0]);
                return None;
            }
            Some(())
        },
    );
}
