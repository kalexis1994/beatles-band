//! The game's focus passes reinterpret Z24S8 as ARGB8 with remap 0xaa93.
//! Live Draw exposes the same depth as a normalized scalar snapshot.
use crate::fragment_shader::rewrite;
use std::{cell::RefCell, collections::HashSet};

const SAMPLE: &str = "rsx_tex[9].Sample(rsx_samp[9], ";
const MAIN: &str = "PSOutput main(PSInput input)";

/// # Safety
/// The renderer provides `count` contiguous, initialized float4 bit patterns.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn band_decodes_depth(values: *const [u32; 4], count: u32) -> u32 {
    if values.is_null() || !values.is_aligned() || count > 2048 {
        return 0;
    }
    // SAFETY: the fragment constant buffer is borrowed only for this draw.
    let constants = unsafe { std::slice::from_raw_parts(values, count as usize) };
    // The decoder takes the dot product of three bytes with these weights.
    let weights = [1.0_f32 / 256.0, 1.0 / 65536.0, 1.0 / 16777216.0].map(f32::to_bits);
    // Normalization by 2^24 - 1 instead of 2^24 moves each positive
    // weight up one representable float. Accept exactly those encodings.
    u32::from(constants.iter().any(|value| {
        weights
            .iter()
            .zip(value)
            .all(|(&weight, &bits)| bits == weight || bits == weight + 1)
    }))
}

const DEPTH_SAMPLE: &str = r#"float4 band_sample_depth(float2 uv) {
    float depth = rsx_tex[9].Sample(rsx_samp[9], uv).r;
    uint z24 = (uint)round(saturate(depth) * 16777215.0);
    uint3 bytes = uint3(z24 >> 16, z24 >> 8, z24) & 255u;
    return float4(float3(bytes) / 255.0, 1.0);
}
"#;

pub(super) fn adapt_depth_samples(source: &str) -> Option<String> {
    // Leftover bindings are common. Only the three-channel byte decoder
    // can use this view. The stencil channel isn't part of the snapshot.
    let (header, main) = source.split_once(MAIN)?;
    if !main.contains(SAMPLE)
        || !main.contains("floor(")
        || !main.contains("dot(")
        || main
            .lines()
            .filter(|line| line.contains("rsx_tex[9]"))
            .any(|line| !line.contains(SAMPLE) || !line.ends_with(".xyz = _v.xyz; }"))
    {
        return None;
    }
    let body = main.replace(SAMPLE, "band_sample_depth(");
    Some(format!("{header}{DEPTH_SAMPLE}{MAIN}{body}"))
}

thread_local! {
    // The renderer owns both the pipeline cache and this index. A cache hit
    // skips translation but still needs the matching depth resource.
    static DEPTH_PROGRAMS: RefCell<HashSet<u64>> = RefCell::default();
}

#[unsafe(no_mangle)]
pub extern "C" fn band_uses_packed_depth(key: u64) -> bool {
    DEPTH_PROGRAMS.with_borrow(|programs| programs.contains(&key))
}

/// # Safety
/// The fragment translator lends its exclusive, initialized output buffer
/// of `capacity` bytes until this call returns.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn band_depth_shader(key: u64, output: *mut u8, capacity: usize) -> bool {
    if output.is_null() || !(1..=262144).contains(&capacity) {
        return false;
    }
    // SAFETY: the lifetime of this slice ends before returning to Live Draw.
    let buffer = unsafe { std::slice::from_raw_parts_mut(output, capacity) };
    let adapted = rewrite(buffer, adapt_depth_samples);
    if adapted {
        DEPTH_PROGRAMS.with_borrow_mut(|programs| programs.insert(key));
    }
    adapted
}

#[cfg(test)]
mod tests {
    use super::*;
    fn decoder() -> String {
        format!(
            "{MAIN} {{\n{{ float4 _v = {SAMPLE}uv); r[0].xyz = _v.xyz; }}\nreturn dot(floor(rgb), weights); }}"
        )
    }

    #[test]
    fn distinguishes_the_byte_weights_from_color_or_reversed_channels() {
        let weights =
            [[2.0_f32.powi(-8), 2.0_f32.powi(-16), 2.0_f32.powi(-24), 0.0].map(f32::to_bits)];
        let mut reversed = weights;
        let normalized = [[65536.0_f32, 256.0, 1.0, 0.0].map(|byte| (byte / 16777215.0).to_bits())];
        reversed[0].swap(0, 2);
        // SAFETY: each array holds one initialized constant.
        unsafe {
            assert_eq!(band_decodes_depth(weights.as_ptr(), 1), 1);
            assert_eq!(band_decodes_depth(normalized.as_ptr(), 1), 1);
            assert_eq!(band_decodes_depth(reversed.as_ptr(), 1), 0);
            assert_eq!(band_decodes_depth(std::ptr::null(), 1), 0);
            assert_eq!(band_decodes_depth(weights.as_ptr(), 2049), 0);
        }
    }

    #[test]
    fn redirects_only_the_depth_sampler_and_keeps_the_decoder() {
        let shader = adapt_depth_samples(&decoder()).unwrap();
        assert!(shader.contains("band_sample_depth(uv)"));
        assert!(shader.contains("dot(floor(rgb), weights)"));
        assert_eq!(shader.matches(SAMPLE).count(), 1);
        assert!(adapt_depth_samples(&decoder().replace("[9]", "[8]")).is_none());
        assert!(adapt_depth_samples(&decoder().replace(".xyz", ".xyzw")).is_none());
    }

    #[test]
    fn cached_binding_requires_a_successfully_written_variant() {
        let mut source = decoder().into_bytes();
        source.push(0);
        let original = source.clone();
        // SAFETY: both calls use the vector's current allocation and length.
        unsafe {
            assert!(!band_depth_shader(1, source.as_mut_ptr(), source.len()));
            assert_eq!(source, original);
            source.resize(2048, 0);
            assert!(band_depth_shader(2, source.as_mut_ptr(), source.len()));
        }
        assert!(!band_uses_packed_depth(1));
        assert!(band_uses_packed_depth(2));
    }
}
