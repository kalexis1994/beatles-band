use super::*;

fn composite() -> String {
    let mut source = format!("float4 t1 : SV_TARGET1;\n{MULTIPLE}\n    band_sample_depth(uv);\n");
    for unit in [6, 7, 8, 11, 12] {
        source.push_str(&format!("rsx_tex[{unit}].Sample(s, uv);\n"));
    }
    for channel in ['z', 'y', 'x'] {
        source.push_str(&format!("    {{ float4 _v = (float4)(dot(rgb, fp_constants[1])); {SATURATE} r[0].{channel} = _v.{channel}; }}\n"));
    }
    source + "    PSOutput _out;\n    float4 _o0 = r[0];\n    return _out;\n}"
}

#[test]
fn captures_excess_before_the_matrix_clamps_without_changing_guest_rgb() {
    let shader = lighting_outputs(&composite()).unwrap();
    for channel in ['x', 'y', 'z'] {
        assert!(shader.contains(&format!("band_grade.{channel} = _v.{channel}; {SATURATE}")));
    }
    assert_eq!(shader.matches(SATURATE).count(), 3);
    assert!(shader.contains("band_grade - 1.0"));
}

#[test]
fn unrelated_passes_only_attenuate_the_light_by_their_coverage() {
    for shader in [
        composite().replace("rsx_tex[11]", "rsx_tex[2]"),
        composite().replace("r[0].x", "r[1].x"),
        composite().replace("band_sample_depth", "noise"),
        composite().replace("    PSOutput _out;", "    r[0] *= 2;\n    PSOutput _out;"),
    ] {
        let result = lighting_outputs(&shader).unwrap();
        assert!(!result.contains("band_grade"));
        assert!(result.contains("saturate(_out.t0.a)"));
    }
    let single = lighting_outputs(&format!("{SINGLE}\n discard; return color; }}")).unwrap();
    assert!(single.contains("discard;"));
    assert!(single.contains("saturate(output.color.a)"));
}

#[test]
fn malformed_and_short_translations_are_unchanged() {
    assert!(lighting_outputs("unknown").is_none());
    let mut short = composite().into_bytes();
    short.push(0);
    let before = short.clone();
    // SAFETY: The buffer is writable for exactly the supplied byte count.
    unsafe {
        assert!(!band_lighting_outputs(short.as_mut_ptr(), short.len()));
        assert!(!band_lighting_outputs(std::ptr::null_mut(), 1));
    }
    assert_eq!(short, before);
}

#[test]
fn headroom_is_relative_to_diffuse_white_and_bounded() {
    assert_eq!(band_hdr_headroom(406.0), 1.0);
    assert_eq!(band_hdr_headroom(4000.0), band_hdr_headroom(1000.0));
    for unknown in [0.0, f32::NAN, f32::INFINITY] {
        assert_eq!(band_hdr_headroom(unknown), band_hdr_headroom(600.0));
    }
}
