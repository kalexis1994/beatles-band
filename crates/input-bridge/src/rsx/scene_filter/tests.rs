use super::*;

const UV: &str = "((input.tc0).xyzw).xy";

#[test]
fn sharp_stage_composites_resolve_edges_without_inventing_depth_or_touching_the_hud() {
    let shader = format!(
        "float4 fp_alpha;\n{MAIN}\n{SCENE}{UV});\nrsx_tex[7].Sample(rsx_samp[7], {UV});\nrsx_tex[11].Sample(rsx_samp[11], {UV});\n    PSOutput _out;\n    return _out;\n}}"
    );
    let filtered = specialize(&shader).unwrap();
    assert!(filtered.contains("band_span("));
    assert!(filtered.contains("band_scene(band_corner, "));
    assert!(!filtered.contains("band_blur("));
    assert!(!filtered.contains("rsx_tex[9]"));
    assert!(specialize(&shader.replacen(UV, "custom_uv", 1)).is_none());
    assert!(specialize(&shader.replace("rsx_tex[7]", "other")).is_none());
    assert!(specialize(&filtered).is_none());
}

fn composite() -> String {
    format!(
        "float4 fp_alpha;\n{MAIN}\n{DEPTH}{UV})); r[0].xyz = _v.xyz; }}\n{SCENE}{UV});\n{BLUR}{UV});\nclamp(abs((radius)), -1.0, 1.0);\nrsx_tex[7].Sample(a,b); rsx_tex[11].Sample(c,d);\nreturn _out; }}"
    )
}

#[test]
fn profiles_preserve_original_focus_and_hdr_exports() {
    let shader = composite().replace("return _out;", "_out.t1 = light; return _out;");
    assert!(specialize(&shader.replace("float4 fp_alpha;", "")).is_none());
    let high = specialize(&shader).unwrap();
    assert!(high.contains(&format!("band_blur({UV})")));
    assert!(high.ends_with("_out.t1 = light; return _out; }"));
    assert!(high.contains("clamp(abs((radius))"));
    assert!(specialize(&high).is_none());
}

#[test]
fn chromatic_lens_shares_one_edge_decision_across_channels() {
    let samples = ["red", "green", "blue", UV]
        .map(|uv| format!("{SCENE}{uv});"))
        .join("\n");
    let shader = composite()
        .replace(&format!("{SCENE}{UV});"), &samples)
        .replace(UV, "((r[2]).xyzw).xy");
    let filtered = specialize(&shader).unwrap();
    assert_eq!(filtered.matches("band_scene(band_corner, ").count(), 4);
    assert_eq!(filtered.matches(" = band_edge(").count(), 1);
    assert!(filtered.contains("band_scene(band_corner, green)"));
}

#[test]
fn ambiguous_passes_keep_the_original_pipeline() {
    for shader in [
        composite().replace(BLUR, "other("),
        composite().replace("rsx_tex[11]", "rsx_tex[1]"),
        composite().replace(DEPTH, ""),
        composite().replace(SCENE, "rsx_tex[6].Sample(other, "),
        composite().replace("clamp(abs((", "other("),
        composite().replace(&format!("{BLUR}{UV}"), &format!("{BLUR}different")),
        composite().replace(SCENE, &format!("{SCENE}{UV}); {SCENE}")),
    ] {
        assert!(specialize(&shader).is_none());
    }
}

#[allow(unsafe_code)]
#[test]
fn compiler_owns_only_the_returned_copy() {
    use super::bridge::{band_release_filter, band_scene_filter};
    let source = composite();
    // SAFETY: Valid input remains live, invalid ranges must be rejected
    // before dereferencing, and each returned pointer is released once.
    unsafe {
        assert!(band_scene_filter(std::ptr::null(), 8, 0).is_null());
        assert!(band_scene_filter(source.as_ptr(), 256 * 1024, 0).is_null());
        let edited = band_scene_filter(source.as_ptr(), source.len(), 0);
        assert!(!edited.is_null());
        assert!(std::ffi::CStr::from_ptr(edited).to_bytes().len() > source.len());
        band_release_filter(edited);
    }
    assert_eq!(source, composite());
}
