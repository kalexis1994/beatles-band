//! Applied only to validated scene composites, after grading and before
//! hardware UNORM conversion. The light plane is a signed FP16 attachment.
const RGBA8: u32 = 0;
const COLOR_AND_LIGHT: u32 = 2;
const RETURN: &str = "    return _out;";
const COLOR: &str = "    _out.t0 = (_o0 == _o0) ? _o0 : (float4)0;";

pub(super) fn preserve_gradients(mut shader: String, target: u32) -> String {
    let Some((body, _)) = shader.rsplit_once(RETURN) else {
        return shader;
    };
    if !body.contains(COLOR) || body.contains("band_base_rgb") {
        return shader;
    }
    let adjustment = match target {
        COLOR_AND_LIGHT
            if body.contains("    _out.t1 = float4(") && body.contains("saturate(_out.t0.a));") =>
        {
            include_str!("light_residual.hlsl")
        }
        RGBA8 if body.contains("float4 position : SV_POSITION;") => include_str!("dither.hlsl"),
        _ => return shader,
    };
    shader.insert_str(body.len(), adjustment);
    shader
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_known_color_exports_receive_the_matching_precision_path() {
        let source = format!(
            "float4 position : SV_POSITION;\n{COLOR}\n    _out.t1 = float4(light, saturate(_out.t0.a));\n{RETURN}"
        );
        for target in [1, 3, u32::MAX] {
            assert_eq!(preserve_gradients(source.clone(), target), source);
        }
        let hdr = preserve_gradients(source.clone(), COLOR_AND_LIGHT);
        assert!(hdr.contains("_out.t1.rgb +="));
        assert!(!hdr.contains("_out.t0.rgb ="));
        assert_eq!(preserve_gradients(hdr.clone(), COLOR_AND_LIGHT), hdr);
        let sdr = preserve_gradients(source.clone(), RGBA8);
        assert!(sdr.contains("input.position.xy"));
        assert!(!sdr.contains("_out.t1.rgb +="));
        for shader in [&hdr, &sdr] {
            assert!(shader.contains("fp_alpha.y >= 1.0"));
            assert!(shader.ends_with(RETURN));
        }
        for marker in [RETURN, COLOR, "saturate(_out.t0.a));"] {
            let unknown = source.replace(marker, "");
            assert_eq!(
                preserve_gradients(unknown.clone(), COLOR_AND_LIGHT),
                unknown
            );
        }
    }
}
