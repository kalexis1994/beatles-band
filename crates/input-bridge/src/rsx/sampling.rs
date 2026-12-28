//! Texture source selection and filtering for RSX materials.
use crate::display::Anisotropy;

const LINEAR_LAYOUT: u32 = 0x20;
const UNNORMALIZED_COORDINATES: u32 = 0x40;
const DXT1: u32 = 0x86;
const DXT3: u32 = 0x87;
const DXT5: u32 = 0x88;
const LINEAR_MIPMAP_NEAREST: u32 = 4;
const LINEAR_MIPMAP_LINEAR: u32 = 6;
const LINEAR: u32 = 2;

/// RSX render targets cannot produce compressed blocks. The game reuses
/// their addresses for ordinary textures when a stage unloads. Neither a
/// previous surface nor a feedback copy can supply those bytes.
#[unsafe(no_mangle)]
pub extern "C" fn band_requires_texture_memory(format: u32) -> bool {
    let base = format & !(LINEAR_LAYOUT | UNNORMALIZED_COORDINATES);
    matches!(base, DXT1 | DXT3 | DXT5)
}

/// Both Vulkan and Live Draw keep filter, wrapping and LOD below bit 48.
/// The upper 16 bits select the anisotropic variant.
const ANISOTROPY_SHIFT: u32 = 48;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct MaterialSampler {
    format: u32,
    filter: u32,
    levels: u32,
    control: u32,
    depth_test: u32,
    depth_write: u32,
    blend: u32,
}

/// Receive a normalized 2D texture descriptor and its draw state by value.
/// Keep the original key whenever the shader needs the guest sampler.
#[unsafe(no_mangle)]
pub extern "C" fn band_material_sampler_key(
    key: u64,
    state: MaterialSampler,
    anisotropy: u32,
) -> u64 {
    if state.depth_test & 1 == 0
        || state.depth_write & 1 == 0
        || state.blend & 1 != 0
        || (state.control >> 7) & 0xfff == 0
    {
        return key;
    }
    let level = material_anisotropy(state.format, state.filter, state.levels, anisotropy);
    if level > 1 {
        key | (u64::from(level) << ANISOTROPY_SHIFT)
    } else {
        key
    }
}

fn material_anisotropy(format: u32, filter: u32, levels: u32, anisotropy: u32) -> u32 {
    let minification = (filter >> 16) & 7;
    let magnification = (filter >> 24) & 7;
    if levels > 1
        && format & UNNORMALIZED_COORDINATES == 0
        && band_requires_texture_memory(format)
        && matches!(minification, LINEAR_MIPMAP_NEAREST | LINEAR_MIPMAP_LINEAR)
        && magnification == LINEAR
    {
        match anisotropy {
            q if q == Anisotropy::Native as u32 => 1,
            q if q == Anisotropy::X16 as u32 => 16,
            q if q == Anisotropy::X8 as u32 => 8,
            _ => 4,
        }
    } else {
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const TRILINEAR: u32 = 0x0206_0000;

    #[test]
    fn compressed_images_cannot_sample_a_surface_at_the_same_address() {
        for flags in [0, LINEAR_LAYOUT, UNNORMALIZED_COORDINATES, 0x60] {
            for format in [DXT1, DXT3, DXT5] {
                assert!(band_requires_texture_memory(format | flags));
            }
            // Preserve color, depth and floating-point render passes.
            for format in [0x85, 0x90, 0x9a, 0x9b] {
                assert!(!band_requires_texture_memory(format | flags));
            }
        }
    }

    #[test]
    fn only_opaque_materials_with_depth_and_mip_access_get_a_separate_descriptor() {
        assert_eq!(size_of::<MaterialSampler>(), 28);
        let material = MaterialSampler {
            format: DXT1,
            filter: TRILINEAR,
            levels: 7,
            control: 3072 << 7,
            depth_test: 1,
            depth_write: 1,
            blend: 0,
        };
        let key = (1u64 << 48) - 1;
        assert_eq!(
            band_material_sampler_key(key, material, Anisotropy::Native as u32),
            key
        );
        for (profile, level) in [(0, 4u64), (1, 8), (2, 16), (u32::MAX, 4)] {
            assert_eq!(
                band_material_sampler_key(key, material, profile),
                key | (level << 48)
            );
        }
        for other in [
            MaterialSampler {
                depth_test: 0,
                ..material
            },
            MaterialSampler {
                depth_write: 0,
                ..material
            },
            MaterialSampler {
                blend: 1,
                ..material
            },
            MaterialSampler {
                control: 0,
                ..material
            },
            MaterialSampler {
                levels: 1,
                ..material
            },
        ] {
            assert_eq!(
                band_material_sampler_key(key, other, Anisotropy::X16 as u32),
                key
            );
        }
    }

    #[test]
    fn compressed_textures_keep_the_same_quality_across_memory_layouts() {
        for format in [DXT1, DXT3, DXT5] {
            for layout in [0, LINEAR_LAYOUT] {
                for filter in [TRILINEAR, 0x0204_2000] {
                    assert_eq!(
                        material_anisotropy(format | layout, filter, 2, Anisotropy::X16 as u32),
                        16
                    );
                }
            }
        }
    }

    #[test]
    fn single_level_and_non_material_samples_preserve_the_guest_filter() {
        for (format, filter, levels) in [
            (DXT1, TRILINEAR, 0),
            (DXT1, TRILINEAR, 1),
            (DXT1, 0x0202_0000, 5),
            (DXT1, 0x0205_0000, 5),
            (DXT1, 0x0106_0000, 5),
            (DXT1 | 0x40, TRILINEAR, 5),
            (0x90, TRILINEAR, 5),
            (0xa5, TRILINEAR, 5),
        ] {
            assert_eq!(
                material_anisotropy(format, filter, levels, Anisotropy::X16 as u32),
                1
            );
        }
    }
}
