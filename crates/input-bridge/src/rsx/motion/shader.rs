//! Replay the exact vertex program (including indexed bone palettes) with
//! the previous draw's transform bank. Both clip positions must undergo
//! perspective interpolation before division. Jitter affects coverage only.
const VS_ENTRY: &str = "VSOutput main(VSInput input) {";
const PS_ENTRY: &str = "PSOutput main(PSInput input) {";
const VS_OUTPUT: &str = "struct VSOutput {";
const PS_INPUT: &str = "struct PSInput {";
const TRANSFORMS: &str = "    float4 vp_posoffset;";
const VARYINGS: &str = "
    float4 band_current : TEXCOORD10;
    float4 band_previous : TEXCOORD11;
    nointerpolation float2 band_half_extent : TEXCOORD12;";
const HISTORY: &str = "
    float4 band_previous_c[512];
    float4 band_previous_scale;
    float4 band_previous_offset;
    float4 band_sample;";
const WRAPPER: &str = r#"
VSOutput main(VSInput input) {
    VSOutput result = band_transform(input);
    result.band_current = result.pos;
    result.band_previous = band_prior_transform(input).pos;
    result.band_half_extent = band_sample.zw;
    result.pos.xy += band_sample.xy * result.pos.w;
    return result;
}
"#;
const VELOCITY: &str = r#"
    float4 now = input.band_current;
    float4 prior = input.band_previous;
    float2 displacement = (prior.xy / prior.w - now.xy / now.w) * input.band_half_extent;
    _out.t1.xy = prior.w > 0.00001 && now.w > 0.00001 &&
        all(abs(displacement) <= 2.0 * abs(input.band_half_extent)) ? displacement : float2(0, 0);
"#;

/// Build both programs together so cached and live motion draws share the same interface.
pub(in crate::rsx) fn pair(vs: &str, ps: &str) -> Option<(String, String)> {
    Some((vertex(vs)?, pixel(ps)?))
}

fn vertex(source: &str) -> Option<String> {
    let (header, program) = source.split_once(VS_ENTRY)?;
    if !header.contains(VS_OUTPUT)
        || !header.contains(TRANSFORMS)
        || !header.contains("float4 vp_c[512];")
        || header.contains("TEXCOORD10")
        || !program.contains("Out.pos = float4(")
        || !program.trim_end().ends_with('}')
        || !program.contains("    return Out;")
    {
        return None;
    }
    let header = header
        .replace(VS_OUTPUT, &format!("{VS_OUTPUT}{VARYINGS}"))
        .replace(TRANSFORMS, &format!("{TRANSFORMS}{HISTORY}"));
    let current = program.replace(
        "    return Out;",
        "    Out.band_current = Out.band_previous = 0; Out.band_half_extent = 0;\n    return Out;",
    );
    let previous = current
        .replace("vp_c[", "band_previous_c[")
        .replace("vp_posscale", "band_previous_scale")
        .replace("vp_posoffset", "band_previous_offset");
    Some(format!(
        "{header}VSOutput band_transform(VSInput input) {{{current}\nVSOutput band_prior_transform(VSInput input) {{{previous}{WRAPPER}"
    ))
}

fn pixel(source: &str) -> Option<String> {
    // Single-export programs return the color directly. Preserve that exact
    // function, including discard and NaN sanitization, before adding motion.
    const COLOR_ENTRY: &str = "float4 main(PSInput input) : SV_TARGET {";
    if let Some((header, body)) = source.split_once(COLOR_ENTRY) {
        if !header.contains(PS_INPUT)
            || header.contains("TEXCOORD10")
            || header.contains("struct PSOutput")
            || !body.trim_end().ends_with('}')
        {
            return None;
        }
        let header = header.replace(PS_INPUT, &format!("{PS_INPUT}{VARYINGS}"));
        return Some(format!(
            r#"{header}float4 band_color(PSInput input) {{{body}
struct PSOutput {{ float4 t0 : SV_TARGET0; float4 t1 : SV_TARGET1; }};
{PS_ENTRY}
    PSOutput _out;
    _out.t0 = band_color(input);
    _out.t1 = 0;
    {VELOCITY}
    return _out;
}}
"#
        ));
    }
    let (header, body) = source.split_once(PS_ENTRY)?;
    if !header.contains(PS_INPUT)
        || !header.contains("struct PSOutput {")
        || header.contains("TEXCOORD10")
        || !header.contains("float4 t1 : SV_TARGET1;")
        || !body.contains("    return _out;")
    {
        return None;
    }
    let header = header.replace(PS_INPUT, &format!("{PS_INPUT}{VARYINGS}"));
    let body = body.replace("    return _out;", &format!("{VELOCITY}    return _out;"));
    Some(format!("{header}{PS_ENTRY}{body}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn palette_lookup_uses_the_prior_bank_and_jitter_only_moves_raster_position() {
        let source = format!(
            "{VS_OUTPUT}}}; float4 vp_c[512];{TRANSFORMS}{VS_ENTRY} Out.pos = float4(vp_c[a[0].x + 3] * vp_posscale + vp_posoffset);    return Out;}}\n"
        );
        let adapted = vertex(&source).unwrap();
        assert!(
            adapted.contains(
                "band_previous_c[a[0].x + 3] * band_previous_scale + band_previous_offset"
            )
        );
        assert_eq!(adapted.matches("result.pos.xy +=").count(), 1);
        assert!(vertex(&adapted).is_none());
    }
    #[test]
    fn single_export_programs_keep_their_color_and_gain_velocity() {
        let source =
            "struct PSInput {}; float4 main(PSInput input) : SV_TARGET { discard; return 1; }";
        let adapted = pixel(source).unwrap();
        assert!(adapted.contains("band_color(PSInput input) { discard; return 1; }"));
        assert!(adapted.contains("_out.t0 = band_color(input);"));
        assert!(adapted.contains("_out.t1.xy ="));
        assert!(pixel(&adapted).is_none());
    }

    #[test]
    fn preserves_alpha_test_and_requires_a_spare_guest_output() {
        let source = format!(
            "{PS_INPUT}}}; struct PSOutput {{ float4 t1 : SV_TARGET1; }};{PS_ENTRY} discard;    return _out; }}"
        );
        let shader = pixel(&source).unwrap();
        assert!(shader.contains("discard;"));
        assert!(shader.contains("prior.xy / prior.w - now.xy / now.w"));
        assert!(pixel(&source.replace("SV_TARGET1", "OTHER")).is_none());
    }
}
