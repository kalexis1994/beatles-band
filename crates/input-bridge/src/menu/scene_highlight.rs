//! The two scene fonts encode coverage in red. SceneTextBlend maps it to
//! alpha and supplies white RGB so the label tint controls the result.
use crate::fragment_shader::{SAMPLE, rewrite};

fn normalize_coverage(source: &str) -> Option<String> {
    if source.matches(SAMPLE).count() != 1 {
        return None;
    }
    // The two BC1 atlases peak near 0.37 and 0.47. Both solid interiors
    // must reach full opacity while filtered edges retain fractional coverage.
    let mask = format!("float4(1.0, 1.0, 1.0, smoothstep(0.0, 0.36, {SAMPLE}.a))");
    Some(source.replace(SAMPLE, &mask))
}

/// # Safety
/// Live Draw lends an exclusive buffer of `capacity` initialized bytes.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn band_scene_highlight_shader(output: *mut u8, capacity: usize) -> bool {
    if output.is_null() || !(1..=262144).contains(&capacity) {
        return false;
    }
    // SAFETY: the translator owns the allocation until this call returns.
    let buffer = unsafe { std::slice::from_raw_parts_mut(output, capacity) };
    rewrite(buffer, normalize_coverage)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_scene_sample_changes_and_host_tint_is_preserved() {
        let source = format!("return {SAMPLE} * tint;");
        let result = normalize_coverage(&source).unwrap();
        assert!(result.contains("smoothstep(0.0, 0.36, "));
        assert!(result.ends_with(" * tint;"));
        assert_eq!(result.matches(SAMPLE).count(), 1);
    }

    #[test]
    fn unexpected_or_oversized_edits_leave_the_shader_intact() {
        for mut buffer in [
            format!("{SAMPLE}\0").into_bytes(),
            format!("{SAMPLE}{SAMPLE}\0").into_bytes(),
            b"unknown\0".to_vec(),
        ] {
            let original = buffer.clone();
            assert!(!rewrite(&mut buffer, normalize_coverage));
            assert_eq!(buffer, original);
        }
    }
}
