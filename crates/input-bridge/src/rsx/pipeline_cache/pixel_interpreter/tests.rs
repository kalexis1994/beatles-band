use super::*;

fn source(instructions: &str) -> String {
    format!(
        "struct PSInput {{}};\n#define _rsx_inv_w(p) (1.0 / (p).w)\ncbuffer PSConstants : register(b1) {{\n    float4 fp_constants[1];\n}};\nfloat4 cc0 = (float4)0; float4 cc1 = (float4)0;\n{instructions}    PSOutput _out;\n    float4 _o0 = r[0];\n    _out.t0 = (_o0 == _o0) ? _o0 : (float4)0;\n    return _out;\n}}"
    )
}

const SAMPLE: &str = "    { float4 _v = (float4)(rsx_tex[0].Sample(rsx_samp[0], ((input.tc0).xyzw).xy)); r[0].xyz = _v.xyz; }\n";
#[test]
fn buffered_color_and_texture_operations_keep_exact_lanes() {
    let multiply_add = concat!(
        "    { float4 _v = (float4)((-((r[0]).xyzw)) * ((fp_constants[0]).wwww)",
        " + ((input.tc2).yyyy)) * 2.0; _v = saturate(_v); r[0].xw = _v.xw; }\n",
    );
    let program = decode(&source(&format!("{SAMPLE}{multiply_add}"))).unwrap();
    assert_eq!(program[0], [2, 1, 1, 0]);
    assert_eq!(program[1], [23 | 7 << 12, 0, 0, 0]);
    assert_eq!(program[2], [4 | 9 << 12 | 3 << 16, 0x1e400, 0xff20, 0x550a]);
}

#[test]
fn special_outputs_unrecognized_samples_and_excess_operations_fall_back() {
    let valid = source(SAMPLE);
    for invalid in [
        valid.replace("r[0]", "h[0]"),
        valid.replace("tc0", "tc1"),
        valid.replace("return _out;", "discard; return _out;"),
        valid.replace("xyz =", "xz ="),
        valid.replace("fp_constants[1]", "fp_constants[65]"),
        source(&SAMPLE.repeat(97)),
    ] {
        assert!(decode(&invalid).is_none());
    }
    assert!(decode(&source(&SAMPLE.repeat(96))).is_some());
}

#[test]
fn perspective_division_requires_the_exact_zero_guard() {
    let rhs = "(abs(((input.tc3 * _rsx_inv_w(input.position))).xyzw) > 0.0 ? (((input.tc3 * _rsx_inv_w(input.position))).xyzw) / sqrt(abs(((r[0]).yyyy).x)) : (float4)0.0)";
    assert_eq!(
        expression::lower(rhs, 1),
        Some([59, 0xe40f, 0xe40f, 0x5500])
    );
    assert!(expression::lower(&rhs.replacen("tc3", "tc2", 1), 1).is_none());
    assert!(expression::lower("(fp_constants[1]).xyzw", 1).is_none());
    assert!(expression::lower("(r[8]).xyzw", 1).is_none());
}

#[test]
fn a_negative_infinite_log_does_not_change_unselected_channels() {
    // The GPU must use component selection for a non-finite register.
    // Dynamic vector indexing can introduce zero times infinity on FXC.
    let log = expression::lower("log2(((r[0]).xyzw).x)", 1).unwrap();
    let select = expression::lower("(r[0]).yyyy", 1).unwrap();
    assert_eq!(log[0], 29);
    let input = [0.0_f32.log2(), 0.33, 1.0, 2.0];
    let selected = [8, 10, 12, 14].map(|shift: u32| input[((select[1] >> shift) & 3) as usize]);
    assert_eq!(selected, [0.33; 4]);
}
