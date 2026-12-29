//! The same overlay can draw in an SDR menu and over an HDR stage. Schedule
//! bytecode after discovering material pairs so predictions cannot create
//! spurious motion or imported-venue pipeline recipes.
use super::{MAX_SHADER_BYTES, Stages, imported};
use crate::{fragment_shader::SAMPLE, rsx::hdr, vector_prompts};
use std::collections::HashSet;

const DIFFUSE: u16 = 1;
const LIGHT_SPRITE: u16 = DIFFUSE | (1 << 3);

fn vertex_colors(source: &str) -> bool {
    source.contains("saturate(input.col0)") && source.contains("saturate(input.col1)")
}

pub(super) fn needs_cutout(source: &str) -> bool {
    match imported::sampled_units(source) {
        DIFFUSE => true,
        0 => vertex_colors(source),
        _ => false,
    }
}

fn needs_coverage(source: &str) -> bool {
    match imported::sampled_units(source) {
        DIFFUSE | LIGHT_SPRITE => true,
        0 => vertex_colors(source),
        _ => false,
    }
}

fn prompt_material(source: &str) -> bool {
    source.contains("float4 main(PSInput input) : SV_TARGET {")
        && source.contains("float4 fp_constants[1];")
        && source.contains(SAMPLE)
        && vertex_colors(source)
        && !source.contains("discard;")
}

impl Stages {
    pub(super) fn queue_coverage_stages(&mut self, budget: &mut usize) {
        let mut unique = HashSet::new();
        let mut pending = Vec::new();
        for &(id, dxil) in &self.jobs {
            let stage = &self.sources[id];
            if stage.vertex {
                continue;
            }
            let Ok(pixel) = std::str::from_utf8(&stage.text) else {
                continue;
            };
            if !needs_coverage(pixel) || !unique.insert((dxil, pixel)) {
                continue;
            }
            let mut queue = |text: String| {
                if text.len() < MAX_SHADER_BYTES && text.len() <= *budget {
                    *budget -= text.len();
                    pending.push((dxil, text.into_bytes()));
                }
            };
            if let Some(coverage) = hdr::lighting_outputs(pixel) {
                queue(coverage);
            }
            if prompt_material(pixel) {
                for glyph in vector_prompts::default_shaders(pixel) {
                    if let Some(coverage) = hdr::lighting_outputs(&glyph) {
                        queue(coverage);
                    }
                    queue(glyph);
                }
            }
        }
        for (dxil, text) in pending {
            self.enqueue(false, dxil, text);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coverage_respects_alpha_order_shader_model_and_budget() {
        let pixel = "float4 t1 : SV_TARGET1;\nPSOutput main(PSInput input) {\n    rsx_tex[0].Sample(uv);\n    if (!(a > _rsx_alpha_ref)) discard;\n    return _rsx_out;\n}";
        let expected = hdr::lighting_outputs(pixel).unwrap();
        let mut stages = Stages::default();
        for dxil in [true, true, false] {
            stages.enqueue(false, dxil, pixel.as_bytes().to_vec());
        }
        stages.enqueue(true, true, pixel.as_bytes().to_vec());
        stages.enqueue(false, true, pixel.replace("tex[0]", "tex[4]").into_bytes());
        let mut budget = 2 * expected.len();
        stages.queue_coverage_stages(&mut budget);
        assert_eq!(budget, 0);
        assert_eq!(&stages.jobs[5..], &[(5, true), (6, false)]);
        for stage in &stages.sources[5..] {
            assert_eq!(stage.text, expected.as_bytes());
        }
        let mut insufficient = expected.len() - 1;
        stages.queue_coverage_stages(&mut insufficient);
        assert_eq!(stages.jobs.len(), 7);
    }

    #[test]
    fn prompt_artwork_is_limited_to_the_single_output_two_color_pass() {
        let colors = "saturate(input.col0) + saturate(input.col1)";
        assert!(needs_cutout(colors));
        assert!(!needs_cutout("saturate(input.col0)"));
        let pixel = format!(
            "float4 fp_constants[1]; float4 main(PSInput input) : SV_TARGET {{ return {SAMPLE} * ({colors}); }}"
        );
        assert!(prompt_material(&pixel));
        assert!(!prompt_material(&pixel.replace("input.col1", "input.col0")));
        assert!(!prompt_material(
            &pixel.replace("return", "discard; return")
        ));
        let mut stages = Stages::default();
        stages.enqueue(false, false, pixel.into_bytes());
        let mut budget = 4 * 1024 * 1024;
        stages.queue_coverage_stages(&mut budget);
        assert_eq!(stages.jobs.len(), 10);
        for pair in stages.sources[2..].chunks_exact(2) {
            let glyph = str::from_utf8(&pair[1].text).unwrap();
            assert!(glyph.contains("bandGlyph(input.tc0.xy)"));
            assert_eq!(
                pair[0].text,
                hdr::lighting_outputs(glyph).unwrap().as_bytes()
            );
        }
    }
}
