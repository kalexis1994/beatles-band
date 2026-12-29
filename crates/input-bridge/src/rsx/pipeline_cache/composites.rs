//! The disc pairs each scene effect with a vertex program, but only a live
//! draw supplies the fixed state. Use exact observations as startup hints.
//! The renderer still compares both complete sources and every active state.
mod intermediate;
pub(super) mod reduced;
use super::{MAX_PIPELINES, MAX_SHADER_BYTES, MAX_SOURCE_BYTES, PipelineState, Prepared, Recipe};
use crate::rsx::{hdr, packed_depth};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

const MAX_CATALOG_BYTES: usize = 16 * 1024 * 1024;

#[derive(Default, Serialize, Deserialize)]
pub(super) struct SceneEffects {
    pub(super) intermediate: intermediate::IntermediatePasses,
    pub(super) venues: super::venues::StageMaterials,
    // Unfiltered sources are the live recipe keys. Filtering happens later,
    // inside the common pipeline creation callback.
    pairs: BTreeMap<String, BTreeSet<String>>,
    #[serde(skip)]
    bytes: usize,
}

impl SceneEffects {
    pub(super) fn observe(&mut self, vertex: &[u8], pixel: &[u8]) {
        let (Ok(vertex), Ok(pixel)) = (str::from_utf8(vertex), str::from_utf8(pixel)) else {
            return;
        };
        if !pixel.contains("rsx_tex[9].Sample(")
            || ![5, 6, 8, 12]
                .iter()
                .all(|unit| pixel.contains(&format!("rsx_tex[{unit}].Sample(")))
            || pixel.contains("rsx_tex[7].Sample(") != pixel.contains("rsx_tex[11].Sample(")
        {
            return;
        }
        if let Some(depth) = packed_depth::adapt_depth_samples(pixel) {
            self.insert(vertex, depth);
        }
    }

    fn insert(&mut self, vertex: &str, pixel: String) {
        if pixel.len() >= MAX_SHADER_BYTES
            || vertex.len() >= MAX_SHADER_BYTES
            || self.bytes + pixel.len() + vertex.len() > MAX_CATALOG_BYTES
        {
            return;
        }
        let size = pixel.len();
        let effects = self.pairs.entry(vertex.to_owned()).or_default();
        if effects.is_empty() {
            self.bytes += vertex.len();
        }
        if effects.insert(pixel) {
            self.bytes += size;
        }
    }

    pub(super) fn append_candidates<P>(
        &self,
        learned: &Prepared<P>,
        candidates: &mut Vec<Recipe>,
        prefer_hdr: bool,
    ) {
        // Reserve at least half of the remaining slots and source budget
        // for live discoveries. Learned pipelines always take priority.
        let limit = MAX_PIPELINES.saturating_sub(learned.pipelines.len()) / 2;
        let mut available = (MAX_SOURCE_BYTES.saturating_sub(learned.bytes) / 2)
            .saturating_sub(candidates.iter().map(Recipe::bytes).sum());
        for (vertex, effects) in &self.pairs {
            let mut observed = BTreeMap::new();
            for recipe in learned.pipelines.keys().filter(|r| r.vertex == *vertex) {
                observed
                    .entry(recipe.pixel.as_str())
                    .or_insert_with(Vec::new)
                    .push(recipe.state);
            }
            // A companion light target changes the shader and the RTV format.
            // Never carry its state across to the single-output version.
            let mut passes = Vec::new();
            for companion in [prefer_hdr, !prefer_hdr] {
                let pixels: BTreeSet<_> = effects
                    .iter()
                    .filter_map(|source| {
                        if companion {
                            hdr::lighting_outputs(source)
                        } else {
                            Some(source.clone())
                        }
                    })
                    .collect();
                // A new installation has no learned state. Only predict the
                // selected output for validated full-screen depth composites.
                // Conflicting observations must never fall back to a guess.
                let learned_group = pixels
                    .iter()
                    .any(|pixel| observed.contains_key(pixel.as_str()));
                let state = if learned_group {
                    unique_state(&pixels, &observed)
                } else if companion == prefer_hdr {
                    super::venues::scene_state(vertex, companion)
                } else {
                    None
                };
                let Some(state) = state else {
                    continue;
                };
                for pixel in pixels {
                    let full_grade = is_scene_grade(&pixel);
                    if !learned_group && !full_grade {
                        continue;
                    }
                    // A single observation can unlock hundreds of speculative
                    // permutations. Reserve validated grades on both targets
                    // before those guesses, including single-color draws in HDR.
                    let extended = pixel.contains("rsx_tex[14].Sample(");
                    let priority = (!full_grade, companion != prefer_hdr, extended);
                    passes.push((priority, pixel, state));
                }
            }
            passes.sort_by_key(|(priority, ..)| *priority);
            for (_, pixel, state) in passes {
                if candidates.len() >= limit {
                    return;
                }
                let recipe = Recipe {
                    vertex: vertex.clone(),
                    pixel,
                    state,
                };
                if recipe.valid()
                    && !learned.pipelines.contains_key(&recipe)
                    && recipe.bytes() <= available
                {
                    available -= recipe.bytes();
                    candidates.push(recipe);
                }
            }
        }
        self.intermediate
            .append(learned, candidates, prefer_hdr, limit, available);
    }

    #[cfg(test)]
    fn candidates<P>(&self, learned: &Prepared<P>) -> Vec<Recipe> {
        let mut recipes = Vec::new();
        self.append_candidates(learned, &mut recipes, false);
        recipes
    }
}

// Only the common full grade can use this layout without observations.
// Reduced passes have separate material and output checks.
fn is_scene_grade(pixel: &str) -> bool {
    const LIGHTING: u16 = 0x1be0; // 5, 6, 7, 8, 9, 11, 12
    const AUXILIARY: u16 = (1 << 1) | (1 << 13);
    // The extended grade uses both high samplers and omits texture 1.
    // Permuting all three independently would double the cold PSO count.
    const EXTENDED: u16 = LIGHTING | (1 << 13) | (1 << 14);
    let units = super::venues::sampled_units(pixel);
    units & !AUXILIARY == LIGHTING || units == EXTENDED
}

fn unique_state(
    pixels: &BTreeSet<String>,
    observed: &BTreeMap<&str, Vec<PipelineState>>,
) -> Option<PipelineState> {
    let mut matches = pixels
        .iter()
        .filter_map(|pixel| observed.get(pixel.as_str()))
        .flatten();
    let first = *matches.next()?;
    matches.all(|state| *state == first).then_some(first)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shader(effect: &str) -> String {
        let mut shader =
            format!("float4 t1 : SV_TARGET1;\nPSOutput main(PSInput input) {{\n    // {effect}\n");
        for unit in [5, 6, 7, 8, 9, 11, 12] {
            shader.push_str(&format!(
                "    {{ float4 _v = rsx_tex[{unit}].Sample(rsx_samp[{unit}], uv); r[0].xyz = _v.xyz; }}\n"
            ));
        }
        shader.push_str("    floor(dot(a, b));\n    PSOutput _out;\n    return _out;\n}");
        shader
    }

    fn observed(effect: &str, companion: bool) -> Recipe {
        let mut pixel = packed_depth::adapt_depth_samples(&shader(effect)).unwrap();
        let mut state = PipelineState {
            words: [0; 32],
            attribute_mask: 0x101,
        };
        if companion {
            pixel = hdr::lighting_outputs(&pixel).unwrap();
            state.words[18] = 2;
        }
        Recipe {
            vertex: "vertex".into(),
            pixel,
            state,
        }
    }

    #[test]
    fn intermediate_passes_keep_sdr_in_hdr_and_skip_existing_plans() {
        let mut effects = SceneEffects::default();
        let quad = b":ATTR0;:ATTR8;";
        let grade = format!("    rsx_tex[13].Sample(uv);\n{}", shader("grade"));
        let reduced = shader("reduced")
            .replace("rsx_tex[5]", "other")
            .replace("rsx_tex[12]", "other");
        for source in [&grade, &reduced] {
            effects
                .intermediate
                .observe(0x0024_001c, quad, source.as_bytes());
            effects.observe(quad, source.as_bytes());
        }
        let mut cache = Prepared::<()>::new();
        let mut candidates = Vec::new();
        effects.append_candidates(&cache, &mut candidates, true);
        assert_eq!(candidates.len(), 3);
        assert_eq!(
            candidates.iter().filter(|r| r.state.words[18] == 2).count(),
            2
        );
        assert!(
            candidates
                .iter()
                .all(|r| r.pixel.contains("band_sample_depth("))
        );
        let single = candidates.iter().find(|r| r.state.words[18] == 0).unwrap();
        assert!(single.pixel.contains("// grade"));
        cache.insert(single.clone(), ());
        let mut pending = Vec::new();
        effects
            .intermediate
            .append(&cache, &mut pending, true, 1, 0);
        assert!(pending.is_empty());
        effects
            .intermediate
            .append(&cache, &mut pending, true, 1, MAX_SOURCE_BYTES);
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].state.words[18], 2);
    }

    #[test]
    fn reduced_focus_keeps_both_depth_bindings_and_reserves_shared_slots() {
        let mut effects = SceneEffects::default();
        let vertex = b":ATTR0;:ATTR8;";
        let focus = |tag| {
            shader(tag)
                .replace("rsx_tex[5]", "unused")
                .replace("rsx_tex[12]", "rsx_tex[13]")
        };
        let shared = focus("shared");
        let extended = focus("additional");
        for (variation, pixel) in [(0x9c, &extended), (0x0020_001c, &shared), (0x9c, &shared)] {
            effects
                .intermediate
                .observe(variation, vertex, pixel.as_bytes());
        }
        let encoded = serde_json::to_vec(&effects).unwrap();
        let restored: SceneEffects = serde_json::from_slice(&encoded).unwrap();
        let mut cache = Prepared::<()>::new();
        let mut recipes = Vec::new();
        restored
            .intermediate
            .append(&cache, &mut recipes, true, 1, MAX_SOURCE_BYTES);
        let packed = packed_depth::adapt_depth_samples(&shared).unwrap();
        assert_eq!(recipes.len(), 1);
        assert_eq!(recipes[0].pixel, hdr::lighting_outputs(&packed).unwrap());
        cache.insert(recipes.remove(0), ());
        restored.append_candidates(&cache, &mut recipes, true);
        assert_eq!(recipes.len(), 2);
        assert!(recipes.iter().all(|r| r.state.words[18] == 2));
        let native = hdr::lighting_outputs(&shared).unwrap();
        assert!(recipes.iter().any(|r| r.pixel == native));
        assert!(
            recipes
                .iter()
                .any(|r| r.pixel.contains("additional") && r.pixel.contains("band_sample_depth("))
        );
        let sdr = restored.candidates(&cache);
        assert_eq!(sdr.len(), 3);
        assert!(sdr.iter().all(|r| r.state.words[18] == 0));
    }

    #[test]
    fn extended_focus_checks_the_sampler_set_and_packed_decoder() {
        let quad = b":ATTR0;:ATTR8;";
        let mut effects = SceneEffects::default();
        let reduced = shader("focus")
            .replace("rsx_tex[5]", "rsx_tex[14]")
            .replace("rsx_tex[12]", "rsx_tex[13]");
        for (flags, invalid) in [
            (0xbe, reduced.replace("floor(", "other(")),
            (0xbe, reduced.replace("rsx_tex[8]", "other")),
            (0xbe, format!("{reduced} discard;")),
            (0x2be, reduced.clone()),
        ] {
            effects
                .intermediate
                .observe(flags, quad, invalid.as_bytes());
        }
        let cache = Prepared::<()>::new();
        assert!(effects.candidates(&cache).is_empty());
        effects
            .intermediate
            .observe(0x0120_00be, quad, reduced.as_bytes());
        assert_eq!(effects.candidates(&cache).len(), 1);
    }

    #[test]
    fn intermediate_passes_reject_unsupported_layouts_flags_and_invalid_depth() {
        let mut effects = SceneEffects::default();
        let quad = b":ATTR0;:ATTR8;";
        let source = shader("reduced");
        effects
            .intermediate
            .observe(0x0024_001c, b":ATTR0;", source.as_bytes());
        effects
            .intermediate
            .observe(0x0024_021c, quad, source.as_bytes());
        effects.intermediate.observe(
            0x0024_001c,
            quad,
            source.replace("floor(", "other(").as_bytes(),
        );
        assert!(effects.candidates(&Prepared::<()>::new()).is_empty());
    }

    #[test]
    fn cold_grade_requires_a_known_sampler_layout() {
        let base = shader("base");
        let extra = |unit| format!("rsx_tex[{unit}].Sample(uv);");
        assert!(is_scene_grade(&base));
        assert!(!is_scene_grade(&format!("{base}{}", extra(14))));
        let extended = format!("{base}{}{}", extra(13), extra(14));
        assert!(is_scene_grade(&extended));
        assert!(!is_scene_grade(&format!("{extended}{}", extra(1))));
    }

    #[test]
    fn cold_depth_pass_uses_the_requested_target_and_rejects_conflicts() {
        let mut effects = SceneEffects::default();
        let quad = b"float4 a0:ATTR0; float4 a8:ATTR8;";
        for name in ["first", "second"] {
            effects.observe(quad, shader(name).as_bytes());
            effects.observe(b":ATTR0;:ATTR2;:ATTR8;", shader(name).as_bytes());
        }
        for companion in [false, true] {
            let mut cache = Prepared::new();
            let mut recipes = Vec::new();
            effects.append_candidates(&cache, &mut recipes, companion);
            assert_eq!(recipes.len(), 2);
            let mut first = recipes.remove(0);
            assert_eq!(first.state.attribute_mask, 0x101);
            assert_eq!(first.state.words[18], if companion { 2 } else { 0 });
            assert_eq!(first.pixel.contains("_out.t1 ="), companion);
            assert_eq!(first.state.words[11..14], [0, 0, 0]);
            cache.insert(first.clone(), ());
            first.state.words[4] = 1;
            cache.insert(first, ());
            recipes.clear();
            effects.append_candidates(&cache, &mut recipes, companion);
            assert!(recipes.is_empty());
        }
    }

    #[test]
    fn reduced_depth_composites_reuse_the_observed_lighting_target() {
        let mut effects = SceneEffects::default();
        let reduced = shader("reduced")
            .lines()
            .filter(|line| !line.contains("rsx_tex[7]") && !line.contains("rsx_tex[11]"))
            .collect::<Vec<_>>()
            .join("\n");
        effects.observe(b"vertex", shader("base").as_bytes());
        effects.observe(b"vertex", reduced.as_bytes());
        let mut learned = Prepared::new();
        learned.insert(observed("base", true), ());
        let candidates = effects.candidates(&learned);
        assert_eq!(candidates.len(), 1);
        assert_eq!(candidates[0].state.words[18], 2);
        assert_eq!(
            candidates[0].pixel,
            hdr::lighting_outputs(&packed_depth::adapt_depth_samples(&reduced).unwrap()).unwrap()
        );
    }

    #[test]
    fn prepares_unseen_effects_for_the_same_vertex_and_output_only() {
        let mut effects = SceneEffects::default();
        for effect in ["base", "alternate", "alternate"] {
            effects.observe(b"vertex", shader(effect).as_bytes());
        }
        effects.observe(
            b"vertex",
            shader("missing").replace("rsx_tex[9]", "other").as_bytes(),
        );
        effects.observe(b"other", shader("unrelated").as_bytes());
        let encoded = serde_json::to_vec(&effects).unwrap();
        let restored: SceneEffects = serde_json::from_slice(&encoded).unwrap();
        for companion in [false, true] {
            let mut cache = Prepared::new();
            assert!(restored.candidates(&cache).is_empty());
            cache.insert(observed("base", companion), ());
            assert_eq!(
                restored.candidates(&cache),
                [observed("alternate", companion)]
            );
            cache.insert(observed("alternate", companion), ());
            assert!(restored.candidates(&cache).is_empty());
        }
    }

    #[test]
    fn learned_hdr_variations_cannot_displace_a_validated_single_color_grade() {
        let mut effects = SceneEffects::default();
        let mut learned = Prepared::new();
        for companion in [false, true] {
            learned.insert(observed("base", companion), ());
        }
        for effect in ["base", "alternate"] {
            effects.observe(b"vertex", shader(effect).as_bytes());
        }
        let extra = shader("other")
            .replace("rsx_tex[7]", "other")
            .replace("rsx_tex[11]", "other");
        effects.observe(b"vertex", extra.as_bytes());
        let targets = [observed("alternate", true), observed("alternate", false)];
        learned.bytes = MAX_SOURCE_BYTES - 2 * targets.iter().map(Recipe::bytes).sum::<usize>();
        let mut pending = Vec::new();
        effects.append_candidates(&learned, &mut pending, true);
        assert_eq!(pending, targets);
    }

    #[test]
    fn a_tight_budget_prioritizes_the_requested_output_after_imports() {
        let mut effects = SceneEffects::default();
        let mut learned = Prepared::new();
        for effect in ["base", "alternate"] {
            effects.observe(b"vertex", shader(effect).as_bytes());
        }
        for companion in [false, true] {
            learned.insert(observed("base", companion), ());
        }
        let reserved = observed("import", false);
        let max_size = observed("alternate", true)
            .bytes()
            .max(observed("alternate", false).bytes());
        learned.bytes = MAX_SOURCE_BYTES - 2 * (reserved.bytes() + max_size);
        for prefer_hdr in [false, true] {
            let mut recipes = vec![reserved.clone()];
            effects.append_candidates(&learned, &mut recipes, prefer_hdr);
            assert_eq!(
                recipes,
                [reserved.clone(), observed("alternate", prefer_hdr)]
            );
        }
    }

    #[test]
    fn conflicting_observations_do_not_pick_an_arbitrary_state() {
        let mut effects = SceneEffects::default();
        for effect in ["base", "other"] {
            effects.observe(b"vertex", shader(effect).as_bytes());
        }
        let mut learned = Prepared::new();
        let mut recipe = observed("base", true);
        learned.insert(recipe.clone(), ());
        recipe.state.words[4] = 1;
        learned.insert(recipe, ());
        assert!(effects.candidates(&learned).is_empty());
    }
}
