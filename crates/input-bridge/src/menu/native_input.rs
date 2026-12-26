use super::geometry::LabelTransform;
use crate::state;
use input_prompts::controls::Device;

pub(crate) type GuestQuery = extern "C-unwind" fn(u32, u32, u32) -> u32;

#[cfg(windows)]
#[path = "guest_copy.rs"]
mod guest_copy;

#[cfg(windows)]
pub(crate) fn snapshot(base: *const u8, query: GuestQuery) -> super::Layout {
    let copy = |address, buffer: &mut [u8]| guest_copy::read(base, address, buffer);
    let count = |list_state| Some(query(0x003a_bdf0, 0x00ba_5f00, list_state));
    super::guest_ui::snapshot(&super::guest_ui::Memory(&copy), &count).unwrap_or_default()
}

#[cfg(not(windows))]
pub(crate) fn snapshot(_: *const u8, _: GuestQuery) -> super::Layout {
    super::Layout::default()
}

#[unsafe(no_mangle)]
pub extern "C" fn band_pointer_event(x: f32, y: f32, event: u32) {
    let mut input = state();
    use super::PointerEvent;
    let event = match event {
        0 => PointerEvent::Move,
        1 => PointerEvent::Press,
        2 => PointerEvent::Release,
        3 => PointerEvent::Leave,
        _ => return input.menu.cancel(),
    };
    if input.menu.pointer_event([x, y], event) {
        input.controls.active = Device::Mouse;
    }
}

/// # Safety
/// The sink lends an exclusive transform copy and contiguous guest spans
/// covering the indexed label and the first 64 KiB of its font until return.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn band_menu_label(
    transform: *mut LabelTransform,
    vertices: *const u8,
    len: usize,
    font: *const u8,
    font_len: usize,
) -> u32 {
    if transform.is_null()
        || vertices.is_null()
        || font.is_null()
        || font_len != 65536
        || !(4 * 36..=512 * 4 * 80).contains(&len)
    {
        return 0;
    }
    // SAFETY: the adapter owns this stack copy exclusively until return.
    let transform = unsafe { &mut *transform };
    if !transform.may_be_label() || state().menu.position.is_none() {
        return 0;
    }
    // SAFETY: the caller checked both mappings and keeps the draw alive.
    let (vertices, font) = unsafe {
        (
            std::slice::from_raw_parts(vertices, len),
            std::slice::from_raw_parts(font, font_len),
        )
    };
    let signature = font.iter().fold(0xcbf29ce484222325u64, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x100000001b3)
    });
    transform
        .label(vertices, signature)
        .map_or(0, |label| state().menu.draw(label, transform) as u32)
}
