//! Specialize the final depth-of-field composite. The guest samples the
//! sharp scene once or with separate lens offsets for R, G, B and alpha.
//! One edge decision applies to all color samples before the focus blend.
#[allow(unsafe_code)]
mod bridge;
mod precision;

const MAIN: &str = "PSOutput main(PSInput input) {";
const DEPTH: &str = "    { float4 _v = (float4)(band_sample_depth(";
const SCENE: &str = "rsx_tex[6].Sample(rsx_samp[6], ";
const BLUR: &str = "rsx_tex[8].Sample(rsx_samp[8], ";

fn focus_coordinates(body: &str) -> Option<(&str, &str, &str)> {
    let (before, samples) = body.split_once(DEPTH)?;
    let (uv, _) = samples.split_once(")); ")?;
    if uv.len() > 64
        || uv.contains('\n')
        || !uv.ends_with(").xy")
        || before.contains(SCENE)
        || samples.contains("band_sample_depth(")
        || !matches!(samples.matches(SCENE).count(), 1 | 4)
        || samples.matches(BLUR).count() != 1
        || !samples.contains(&format!("{BLUR}{uv})"))
        || !samples.contains(&format!("{SCENE}{uv})"))
    {
        return None;
    }
    // Require the lens blend and bloom reads, not merely bound textures.
    let (_, blend) = samples.split_once(BLUR)?;
    if !blend.contains("clamp(abs((")
        || !samples.contains("rsx_tex[7].Sample(")
        || !samples.contains("rsx_tex[11].Sample(")
    {
        return None;
    }
    Some((before, uv, samples))
}

// Some shots composite the sharp scene with bloom but have no depth of
// field. Require matching scene and bloom coordinates and a single scene
// read. A warped lens pass needs the validated focus path instead.
fn sharp_composite(header: &str, body: &str) -> Option<String> {
    const UV: &str = "((input.tc0).xyzw).xy";
    if body.contains("band_sample_depth(")
        || body.contains(BLUR)
        || body.contains("rsx_tex[9].Sample(")
        || body.matches(SCENE).count() != 1
        || ![6, 7, 11]
            .into_iter()
            .all(|unit| body.contains(&format!("rsx_tex[{unit}].Sample(rsx_samp[{unit}], {UV})")))
        || !body.contains("    PSOutput _out;")
    {
        return None;
    }
    let edges = include_str!("scene_filter/edges.hlsl");
    let filtered = body.replace(SCENE, "band_scene(band_corner, ");
    Some(format!(
        "{header}{edges}\n{MAIN}\n    float3 band_corner = band_edge({UV});{filtered}"
    ))
}

/// Keep the startup recipe and live draw on identical pixel bytecode.
pub(super) fn for_target(source: &str, target: u32) -> Option<String> {
    specialize(source).map(|shader| precision::preserve_gradients(shader, target))
}

pub(super) fn specialize(source: &str) -> Option<String> {
    if !source.contains("float4 fp_alpha;") || source.contains("band_edge(") {
        return None;
    }
    let (header, body) = source.split_once(MAIN)?;
    if !body.contains(DEPTH) {
        return sharp_composite(header, body);
    }
    let (before, uv, samples) = focus_coordinates(body)?;
    let edges = include_str!("scene_filter/edges.hlsl");
    let focus = include_str!("scene_filter/focus.hlsl");
    let samples = samples
        .replace(SCENE, "band_scene(band_corner, ")
        .replace(BLUR, "band_blur(");
    Some(format!(
        "{header}{edges}\n{focus}\n{MAIN}{before}    float3 band_corner = band_edge({uv});\n{DEPTH}{samples}"
    ))
}

#[cfg(test)]
mod tests;
