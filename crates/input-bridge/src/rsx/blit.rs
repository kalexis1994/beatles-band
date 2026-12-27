//! NV3089 copies can overlap several render targets at different base addresses.
//! The first allocated target can be an unwritten bootstrap surface.

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Surface {
    serial: u64,
    offset: u32,
    pitch: u32,
    width: u32,
    height: u32,
}

#[repr(C)]
#[derive(Debug, PartialEq)]
pub struct View {
    slot: i32,
    x: u32,
    y: u32,
}

const MISSING: View = View {
    slot: -1,
    x: 0,
    y: 0,
};

struct CopyRect {
    address: u32,
    pitch: u32,
    width: u32,
    height: u32,
}

impl CopyRect {
    fn select(&self, surfaces: &[Surface], source: bool) -> View {
        if self.width == 0 || self.height == 0 || self.pitch == 0 || !self.pitch.is_multiple_of(4) {
            return MISSING;
        }
        let last_row = u64::from(self.height - 1) * u64::from(self.pitch);
        let end = u64::from(self.address) + last_row + u64::from(self.width) * 4;
        if end > 1 << 32 {
            return MISSING;
        }
        let mut best = None;
        let mut view = MISSING;
        for (slot, surface) in surfaces.iter().enumerate() {
            if source && surface.serial == 0 {
                continue;
            }
            // A transfer-only surface has no declared pitch until bound as
            // a render target. Live Draw allocates it at pitch / 4 texels.
            let pitch = if surface.pitch == 0 {
                surface.width.saturating_mul(4)
            } else {
                surface.pitch
            };
            let Some(delta) = self.address.checked_sub(surface.offset) else {
                continue;
            };
            if pitch != self.pitch || !delta.is_multiple_of(4) {
                continue;
            }
            let x = delta % pitch / 4;
            let y = delta / pitch;
            if self.width > surface.width.min(pitch / 4).saturating_sub(x)
                || self.height > surface.height.saturating_sub(y)
            {
                continue;
            }
            // Read the latest producer. Write to the closest compatible
            // allocation so split transfers stay together across tiles.
            let rank = if source {
                (surface.serial, u64::from(surface.offset))
            } else {
                (u64::from(surface.offset), surface.serial)
            };
            if best.is_none_or(|previous| rank > previous) {
                best = Some(rank);
                view = View {
                    slot: slot as i32,
                    x,
                    y,
                };
            }
        }
        view
    }
}

/// # Safety
/// The renderer lends an initialized, immutable array of count descriptors
/// for this call only. Slots without a matching texture have zero extent.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn band_select_view(
    surfaces: *const Surface,
    count: u32,
    address: u32,
    pitch: u32,
    width: u32,
    height: u32,
    source: u32,
) -> View {
    if surfaces.is_null() || !surfaces.is_aligned() || count > 64 {
        return MISSING;
    }
    // SAFETY: native/blit_view.h owns up to MAX_SURFACES stack entries.
    let surfaces = unsafe { std::slice::from_raw_parts(surfaces, count as usize) };
    CopyRect {
        address,
        pitch,
        width,
        height,
    }
    .select(surfaces, source != 0)
}

#[cfg(test)]
mod tests;
