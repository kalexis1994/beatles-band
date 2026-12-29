//! Schedule missing bytecode separately from device-owned pipeline creation.
use super::{
    super::{MAX_SHADER_BYTES, MAX_SOURCE_BYTES, Recipe},
    Compile,
    stages::Stages,
};
use std::{
    borrow::Cow,
    collections::{HashMap, HashSet},
    time::Instant,
};

/// The render thread lends exactly `length` bytes. Bit zero is a file
/// presence hint. Bit one selects the shader model for both stages.
pub(crate) type Probe = extern "C" fn(bool, bool, *const u8, u32) -> u32;
pub(in crate::rsx::pipeline_cache) const PRESENT: u32 = 1;
pub(in crate::rsx::pipeline_cache) const DXIL: u32 = 2;

pub(crate) struct RecipeCompiler {
    pub probe: Probe,
    pub compile: Compile,
}

pub(in crate::rsx::pipeline_cache) fn pixel_source(recipe: &Recipe) -> Cow<'_, str> {
    if recipe.pixel.contains("rsx_tex[6].Sample(")
        && let Some(filtered) =
            crate::rsx::scene_filter::for_target(&recipe.pixel, recipe.state.words[18])
        && filtered.len() < MAX_SHADER_BYTES
    {
        return Cow::Owned(filtered);
    }
    Cow::Borrowed(&recipe.pixel)
}

impl RecipeCompiler {
    /// Each vertex program selects a model once. A shared pixel program may
    /// therefore need two builds, even when the HLSL is identical.
    fn schedule(&self, recipes: &[Recipe]) -> (Stages, usize) {
        let mut stages = Stages::default();
        let mut vertices = HashMap::new();
        let mut pixels = HashSet::new();
        let mut budget = MAX_SOURCE_BYTES;
        for recipe in recipes {
            if recipe.state.words[19] > 4 {
                continue;
            }
            let vertex = recipe.vertex.as_str();
            let dxil = *vertices.entry(vertex).or_insert_with(|| {
                let status = (self.probe)(true, false, vertex.as_ptr(), vertex.len() as u32);
                let dxil = status & DXIL != 0;
                if status & PRESENT == 0 && vertex.len() <= budget {
                    budget -= vertex.len();
                    stages.enqueue(true, dxil, vertex.as_bytes().to_vec());
                }
                dxil
            });
            let pixel = pixel_source(recipe);
            let size = pixel.len();
            if size <= budget && pixels.insert((dxil, pixel)) {
                budget -= size;
            }
        }
        let unique = vertices.len() + pixels.len();
        for (dxil, pixel) in pixels {
            let status = (self.probe)(false, dxil, pixel.as_ptr(), pixel.len() as u32);
            if status & PRESENT == 0 {
                stages.enqueue(false, dxil, pixel.into_owned().into_bytes());
            }
        }
        (stages, unique)
    }

    /// Join all workers before the device loads bytecode. A failed job is
    /// retried by normal pipeline creation with its existing compiler fallback.
    pub fn precompile(&self, recipes: &[Recipe], mut progress: impl FnMut(usize, usize)) {
        let start = Instant::now();
        let (stages, unique) = self.schedule(recipes);
        let missing = stages.job_count();
        if missing == 0 {
            return;
        }
        progress(0, missing);
        let results = stages.compile(self.compile, &mut progress);
        progress(missing, missing);
        eprintln!(
            "[pipeline-stages] unique={unique} missing={missing} compiled={} failed={} elapsed_ms={}",
            results.compiled,
            results.failed,
            start.elapsed().as_millis()
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rsx::pipeline_cache::PipelineState;

    fn recipe(vertex: &str) -> Recipe {
        Recipe {
            vertex: vertex.into(),
            pixel: "pixel".into(),
            state: PipelineState {
                words: [0; 32],
                attribute_mask: 1,
            },
        }
    }

    extern "C" fn unused(_: bool, _: bool, _: *const u8, _: u32, _: &mut u64) -> i32 {
        0
    }

    #[test]
    fn cached_vertices_select_distinct_models_for_a_shared_pixel_program() {
        extern "C" fn vertices(vertex: bool, _: bool, _: *const u8, size: u32) -> u32 {
            if !vertex {
                0
            } else if size == 1 {
                PRESENT | DXIL
            } else {
                PRESENT
            }
        }
        let compiler = RecipeCompiler {
            probe: vertices,
            compile: unused,
        };
        let recipes = [recipe("a"), recipe("bb"), recipe("cc"), recipe("a")];
        let (stages, unique) = compiler.schedule(&recipes);
        assert_eq!(unique, 5);
        assert_eq!(stages.job_count(), 2);
    }

    #[test]
    fn a_fully_cached_catalog_never_reports_compiler_work() {
        extern "C" fn cached(_: bool, _: bool, _: *const u8, _: u32) -> u32 {
            PRESENT
        }
        let compiler = RecipeCompiler {
            probe: cached,
            compile: unused,
        };
        let mut updates = 0;
        compiler.precompile(&[recipe("a")], |_, _| updates += 1);
        assert_eq!(updates, 0);
    }

    #[test]
    fn precompiled_composite_matches_the_live_filter_for_the_target() {
        let mut sample = recipe("a");
        sample.pixel = "float4 fp_alpha;\nPSOutput main(PSInput input) {\n".into();
        for unit in [6, 7, 11] {
            sample.pixel.push_str(&format!(
                "    rsx_tex[{unit}].Sample(rsx_samp[{unit}], ((input.tc0).xyzw).xy);\n"
            ));
        }
        sample
            .pixel
            .push_str("    PSOutput _out;\n    return _out;\n}");
        for target in [0, 1, 2] {
            sample.state.words[18] = target;
            let live = crate::rsx::scene_filter::for_target(&sample.pixel, target).unwrap();
            assert_eq!(pixel_source(&sample), live);
        }
    }
}
