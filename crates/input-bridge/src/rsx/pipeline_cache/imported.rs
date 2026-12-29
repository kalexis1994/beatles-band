//! Imported venues reuse standard disc materials. Keep the actual paired
//! programs, including cube-map permutations, separately from postprocessing.
//! This predicts startup work only. A live hit still requires the entire key.
use super::{MAX_PIPELINES, MAX_SOURCE_BYTES, PipelineState, Prepared, Recipe};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

const MAX_CATALOG_BYTES: usize = 12 * 1024 * 1024;

/// S3SP standard-family permutations observed during imported venue changes.
/// Select groups rather than individual shader IDs. The sampler checks below
/// exclude unrelated passes sharing those bits. Unknown groups stay live.
pub(super) fn stage_variant(variation: u64) -> bool {
    match (variation >> 16) & 0xff {
        0x62 => true,
        0x00 | 0x40 => variation & 0x4000 != 0,
        _ => false,
    }
}

#[derive(Default, Serialize, Deserialize)]
pub(super) struct StageMaterials {
    pairs: BTreeMap<String, BTreeSet<String>>,
    #[serde(skip)]
    bytes: usize,
}

impl StageMaterials {
    pub(super) fn observe(&mut self, vertex: &[u8], pixel: &[u8]) {
        let (Ok(vertex), Ok(pixel)) = (str::from_utf8(vertex), str::from_utf8(pixel)) else {
            return;
        };
        // The lit stage pass samples both units. The sampler syntax is
        // shared by the array and individually declared texture variants.
        if !pixel.contains("rsx_samp[7]")
            || !pixel.contains("rsx_samp[10]")
            || pixel.contains("rsx_tex[4].Sample")
            || self.bytes + vertex.len() + pixel.len() > MAX_CATALOG_BYTES
        {
            return;
        }
        let pixels = self.pairs.entry(vertex.to_owned()).or_default();
        if pixels.is_empty() {
            self.bytes += vertex.len();
        }
        if pixels.insert(pixel.to_owned()) {
            self.bytes += pixel.len();
        }
    }

    pub(super) fn candidates<P>(&self, learned: &Prepared<P>, enabled: bool) -> Vec<Recipe> {
        let mut candidates = Vec::new();
        if !enabled {
            return candidates;
        }
        // Reserve room for composites and for live discoveries.
        let limit = (MAX_PIPELINES - learned.pipelines.len()) / 4;
        let mut available = (MAX_SOURCE_BYTES - learned.bytes) / 4;
        for (vertex, pixels) in &self.pairs {
            let Some(state) = opaque_state(vertex) else {
                continue;
            };
            for pixel in pixels {
                if candidates.len() >= limit {
                    return candidates;
                }
                let recipe = Recipe {
                    vertex: vertex.clone(),
                    pixel: pixel.clone(),
                    state,
                };
                if recipe.valid()
                    && recipe.bytes() <= available
                    && !learned.pipelines.contains_key(&recipe)
                {
                    available -= recipe.bytes();
                    candidates.push(recipe);
                }
            }
        }
        candidates
    }
}

fn opaque_state(vertex: &str) -> Option<PipelineState> {
    let mut attribute_mask = 0_u32;
    for declaration in vertex.split(":ATTR").skip(1) {
        let unit = declaration.split_once(';')?.0.parse::<u32>().ok()?;
        if unit >= 16 {
            return None;
        }
        attribute_mask |= 1 << unit;
    }
    // Position, UV and either skinned or rigid geometry.
    if attribute_mask & 0x105 != 0x105 {
        return None;
    }
    let mut words = [0; 32];
    // Depth test/write LESS, back-face culling CCW, RGBA, one non-FP16 target.
    words[11..20].copy_from_slice(&[1, 1, 0x201, 1, 0x405, 0x901, 0x01010101, 0, 1]);
    Some(PipelineState {
        words,
        attribute_mask,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    const MESH: &[u8] = b"float4 a0:ATTR0; float4 a2:ATTR2; float4 a3:ATTR3; float4 a8:ATTR8;";
    const LIT: &[u8] = b"rsx_tex[7].Sample(rsx_samp[7], uv); rsx_tex[10].Sample(rsx_samp[10], uv);";

    #[test]
    fn stage_groups_preserve_mesh_variants_and_skip_unrelated_passes() {
        assert!(stage_variant(0x0062_0000));
        assert!(stage_variant(0x0062_1035));
        assert!(stage_variant(0x0040_4000));
        assert!(stage_variant(0x0000_4000));
        assert!(!stage_variant(0x0040_0000));
        assert!(!stage_variant(0x0022_4000));
    }

    #[test]
    fn imported_lighting_survives_the_index_without_a_song_recipe() {
        let mut materials = StageMaterials::default();
        materials.observe(MESH, LIT);
        materials.observe(MESH, LIT);
        materials.observe(MESH, b"rsx_tex[7].Sample(rsx_samp[7], uv);");
        materials.observe(b":ATTR0;:ATTR8;", LIT);
        materials.observe(b":ATTR0;:ATTR2;:ATTR8;:ATTR16;", LIT);
        let saved = serde_json::to_vec(&materials).unwrap();
        let restored: StageMaterials = serde_json::from_slice(&saved).unwrap();
        let mut cache = Prepared::new();
        assert!(restored.candidates(&cache, false).is_empty());
        let recipes = restored.candidates(&cache, true);
        assert_eq!(recipes.len(), 1);
        assert_eq!(recipes[0].state.attribute_mask, 0x10d);
        assert_eq!(recipes[0].state.words[13], 0x201);
        assert_eq!(recipes[0].pixel.as_bytes(), LIT);
        let mut blended = recipes[0].clone();
        blended.state.words[4] = 1;
        cache.insert(blended, ());
        assert_eq!(restored.candidates(&cache, true), recipes);
        cache.insert(recipes[0].clone(), ());
        assert!(restored.candidates(&cache, true).is_empty());
    }

    #[test]
    fn environment_pass_prefers_the_translated_cube_and_respects_space() {
        let mut materials = StageMaterials::default();
        materials.observe(MESH, &[LIT, b"rsx_tex[4].Sample"].concat());
        materials.observe(MESH, &[LIT, b"rsx_tex4.Sample"].concat());
        let mut cache = Prepared::<()>::new();
        let candidates = materials.candidates(&cache, true);
        assert_eq!(candidates.len(), 1);
        assert!(candidates[0].pixel.contains("rsx_tex4.Sample"));
        cache.bytes = MAX_SOURCE_BYTES - 1;
        assert!(materials.candidates(&cache, true).is_empty());
    }
}
