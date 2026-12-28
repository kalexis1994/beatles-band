//! Preserve the light above reference white in the stage color grade.
//! Guest feedback and material reads must continue to see the original RGBA8.
use crate::fragment_shader::rewrite;

const MULTIPLE: &str = "PSOutput main(PSInput input) {";
const SINGLE: &str = "float4 main(PSInput input) : SV_TARGET {";
const SATURATE: &str = "_v = saturate(_v);";

/// Match the terminal RGB matrix only, after the depth and bloom inputs
/// have been resolved. Earlier saturation instructions belong to the effect.
fn color_grade(source: &str) -> Option<String> {
    let (body, export) = source.rsplit_once("    PSOutput _out;")?;
    if !export.contains("float4 _o0 = r[0];")
        || !body.contains("band_sample_depth(")
        || ![6, 7, 8, 11, 12]
            .into_iter()
            .all(|unit| body.contains(&format!("rsx_tex[{unit}].Sample(")))
    {
        return None;
    }
    let mut lines = body.lines().rev();
    let mut matrix = Vec::new();
    for channel in ['x', 'y', 'z'] {
        let line = lines.next()?;
        if !line.contains("(float4)(dot(")
            || !line.contains("fp_constants[")
            || !line.ends_with(&format!("{SATURATE} r[0].{channel} = _v.{channel}; }}"))
        {
            return None;
        }
        matrix.push(line.replace(
            SATURATE,
            &format!("band_grade.{channel} = _v.{channel}; {SATURATE}"),
        ));
    }
    let start = body.trim_end().rsplitn(4, '\n').nth(3)?;
    matrix.reverse();
    Some(format!(
        "{start}\n    float3 band_grade;\n{}\n    PSOutput _out;{export}",
        matrix.join("\n")
    ))
}

/// A single guest target leaves SV_TARGET1 available. Reproduce coverage on
/// the companion target so opaque HUD pixels replace the light behind them.
pub(super) fn lighting_outputs(source: &str) -> Option<String> {
    if source.contains(SINGLE) {
        let shader = source.replacen(SINGLE, "float4 band_color(PSInput input) {", 1);
        return Some(format!("{shader}\n{}", include_str!("hdr/coverage.hlsl")));
    }
    if !source.contains(MULTIPLE) || !source.contains("float4 t1 : SV_TARGET1;") {
        return None;
    }
    let grade = color_grade(source);
    let shader = grade.as_deref().unwrap_or(source);
    let light = if grade.is_some() {
        "4.0 * saturate((band_grade - 1.0) * 0.25)"
    } else {
        "float3(0, 0, 0)"
    };
    let (head, result) = shader.rsplit_once("    return ")?;
    let (name, _) = result.split_once(';')?;
    if !matches!(name, "_out" | "_rsx_out") {
        return None;
    }
    Some(format!(
        "{head}    {name}.t1 = float4({light}, saturate({name}.t0.a));\n    return {result}"
    ))
}

/// # Safety
/// Live Draw lends its writable, nul-terminated translation buffer exclusively
/// for this call. The buffer size is capped by its static allocation.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn band_lighting_outputs(output: *mut u8, capacity: usize) -> bool {
    if output.is_null() || !(1..=262144).contains(&capacity) {
        return false;
    }
    // SAFETY: The translator retains ownership and no borrow escapes.
    rewrite(
        unsafe { std::slice::from_raw_parts_mut(output, capacity) },
        lighting_outputs,
    )
}

#[unsafe(no_mangle)]
pub extern "C" fn band_hdr_playing(previous: bool) -> bool {
    crate::INPUT
        .try_lock()
        .map_or(previous, |input| input.menu.playing())
}

#[unsafe(no_mangle)]
pub extern "C" fn band_hdr_headroom(peak_nits: f32) -> f32 {
    const WHITE: f32 = 203.0;
    let peak = if peak_nits.is_finite() && peak_nits > WHITE {
        peak_nits.min(1000.0)
    } else {
        600.0
    };
    peak / WHITE - 1.0
}

#[cfg(test)]
mod tests;
