use super::geometry::LabelTransform;
use crate::state;
use input_prompts::controls::Device;

#[unsafe(no_mangle)]
pub extern "C" fn band_menu_frame() {
    state().menu.publish()
}

#[unsafe(no_mangle)]
pub extern "C" fn band_pointer_event(x: f32, y: f32, event: u32) {
    let mut input = state();
    let menu = &mut input.menu;
    if event == 3 {
        menu.position = None;
        menu.pointer.leave();
        return;
    }
    if event > 2 || !menu.fresh() {
        menu.cancel();
        return;
    }
    let hit = menu.shown.hit([x, y]);
    menu.position = Some([x, y]);
    menu.pointer.event(hit, event);
    if hit.is_some() {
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
    if !transform.may_be_label() {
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
