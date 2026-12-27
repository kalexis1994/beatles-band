//! Preserve the exact 4.8 fixed-point LOD bounds supplied by NV4097.
//! Truncating the IEEE float representation loses fractional LOD steps.

/// Matches the decoded rsx_be_sampler_desc passed by value by the draw engine.
#[derive(Clone, Copy, Default)]
#[repr(C)]
pub struct Sampler {
    min_linear: u8,
    mag_linear: u8,
    mip_linear: u8,
    mip_present: u8,
    wrap_s: u8,
    wrap_t: u8,
    wrap_r: u8,
    border: u8,
    min_lod: f32,
    max_lod: f32,
}

fn fixed_lod(value: f32) -> u64 {
    (value * 256.0).clamp(0.0, 4095.0) as u64
}

/// Leave bits 48..63 available for the material filter selected at draw time.
#[unsafe(no_mangle)]
pub extern "C" fn band_vulkan_sampler_key(state: Sampler) -> u64 {
    u64::from(state.min_linear & 1)
        | (u64::from(state.mag_linear & 1) << 1)
        | (u64::from(state.mip_linear & 1) << 2)
        | (u64::from(state.mip_present & 1) << 3)
        | (u64::from(state.wrap_s & 15) << 4)
        | (u64::from(state.wrap_t & 15) << 8)
        | (u64::from(state.wrap_r & 15) << 12)
        | (fixed_lod(state.min_lod) << 16)
        | (fixed_lod(state.max_lod) << 28)
        | (u64::from(state.border & 3) << 40)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lod_steps_do_not_alias_or_change_the_material_filter() {
        assert_eq!(size_of::<Sampler>(), 16);
        assert_eq!(std::mem::offset_of!(Sampler, min_lod), 8);
        for step in 0..4096u64 {
            let state = Sampler {
                min_lod: step as f32 / 256.0,
                max_lod: 4095.0 / 256.0,
                ..Sampler::default()
            };
            assert_eq!(band_vulkan_sampler_key(state), (4095 << 28) | (step << 16));
        }
    }

    #[test]
    fn shader_border_modes_have_distinct_descriptors() {
        let state = Sampler {
            wrap_s: 4,
            ..Sampler::default()
        };
        for border in 0..4 {
            let key = band_vulkan_sampler_key(Sampler { border, ..state });
            assert_eq!(key, (u64::from(border) << 40) | 0x40);
        }
    }
}
