//! Specialize the final depth-of-field composite. The guest samples the
//! sharp scene once or with separate lens offsets for R, G, B and alpha.
//! One edge decision applies to all color samples before the focus blend.
#[allow(unsafe_code)]
mod bridge;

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

pub(super) fn specialize(source: &str) -> Option<String> {
    if !source.contains("float4 fp_alpha;") || source.contains("band_edge(") {
        return None;
    }
    let (header, body) = source.split_once(MAIN)?;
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
