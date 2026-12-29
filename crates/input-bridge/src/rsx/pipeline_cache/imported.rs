//! Imported venues reuse disc materials. Store each translated program pair
//! once alongside the possible fixed states for its pass.
//! A live hit still requires the entire key.
mod passes;
mod warmup;
use super::{MAX_PIPELINES, MAX_SOURCE_BYTES, Prepared, Recipe};
use crate::rsx::motion;
use passes::Pass;
pub(super) use passes::{needs_lit_cutout, sampled_units};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
pub(super) use warmup::ImportWarmup;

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
    pairs: BTreeMap<String, BTreeMap<String, BTreeSet<Pass>>>,
    #[serde(skip)]
    bytes: usize,
    // Device settings never enter the reusable disc index.
    #[serde(skip)]
    motion: bool,
}

impl StageMaterials {
    pub(super) fn opaque_programs(&self) -> impl Iterator<Item = (&str, &str)> {
        self.pairs.iter().flat_map(|(vertex, pixels)| {
            pixels
                .iter()
                .filter(|(_, passes)| passes.contains(&Pass::Opaque))
                .map(move |(pixel, _)| (vertex.as_str(), pixel.as_str()))
        })
    }

    pub(super) fn for_output(mut self, provider: crate::display::Reconstruction) -> Self {
        self.motion = provider != crate::display::Reconstruction::Off;
        self
    }

    pub(super) fn observe(&mut self, family: &str, variation: u64, vertex: &[u8], pixel: &[u8]) {
        let (Ok(vertex), Ok(pixel)) = (str::from_utf8(vertex), str::from_utf8(pixel)) else {
            return;
        };
        let Some(mask) = attribute_mask(vertex) else {
            return;
        };
        let passes = Pass::matching(family, variation, mask, pixel);
        if passes.is_empty() || self.bytes + vertex.len() + pixel.len() > MAX_CATALOG_BYTES {
            return;
        }
        let pixels = self.pairs.entry(vertex.to_owned()).or_default();
        if pixels.is_empty() {
            self.bytes += vertex.len();
        }
        let stored = pixels.entry(pixel.to_owned()).or_default();
        if stored.is_empty() {
            self.bytes += pixel.len();
        }
        stored.extend(passes);
    }

    pub(super) fn candidates<P>(&self, learned: &Prepared<P>, enabled: bool) -> Vec<Recipe> {
        if !enabled {
            return Vec::new();
        }
        // Motion sources include a second transform program. Keep the overall
        // prediction cap at half the available cache, including composites.
        self.within_budget(learned, if self.motion { 3 } else { 4 })
    }

    fn within_budget<P>(&self, learned: &Prepared<P>, divisor: usize) -> Vec<Recipe> {
        let mut candidates = Vec::new();
        let limit = (MAX_PIPELINES - learned.pipelines.len()) / divisor;
        let mut available = (MAX_SOURCE_BYTES - learned.bytes) / divisor;
        for (vertex, pixels) in &self.pairs {
            let Some(mask) = attribute_mask(vertex) else {
                continue;
            };
            for (pixel, passes) in pixels {
                for pass in passes {
                    if candidates.len() >= limit {
                        return candidates;
                    }
                    let mut state = pass.state(mask);
                    // Only opaque depth-writing geometry exports velocity.
                    // Unsupported pairs keep their original single-target layout.
                    let (vertex, pixel) = if self.motion
                        && *pass == Pass::Opaque
                        && let Some(pair) = motion::shader_pair(vertex, pixel)
                    {
                        const COLOR_AND_MOTION: u32 = 3; // BAND_COLOR_AND_MOTION
                        state.words[18] = COLOR_AND_MOTION;
                        pair
                    } else {
                        (vertex.clone(), pixel.clone())
                    };
                    let recipe = Recipe {
                        vertex,
                        pixel,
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
        }
        candidates
    }
}

fn attribute_mask(vertex: &str) -> Option<u32> {
    let mut attribute_mask = 0_u32;
    for declaration in vertex.split(":ATTR").skip(1) {
        let unit = declaration.split_once(';')?.0.parse::<u32>().ok()?;
        if unit >= 16 {
            return None;
        }
        attribute_mask |= 1 << unit;
    }
    (attribute_mask & 1 != 0).then_some(attribute_mask)
}

#[cfg(test)]
mod tests {
    use super::*;
    const MESH: &[u8] = b"float4 a0:ATTR0; float4 a2:ATTR2; float4 a3:ATTR3; float4 a8:ATTR8;";
    const LIT: &[u8] = b"rsx_tex[7].Sample(rsx_samp[7], uv); rsx_tex[10].Sample(rsx_samp[10], uv);";

    #[test]
    fn only_depth_writing_geometry_uses_the_live_motion_pair() {
        use crate::display::Reconstruction::{Dlss, Fsr, Off};
        let vertex = "struct VSOutput {}; float4 vp_c[512];    float4 vp_posoffset;
        float4 a0:ATTR0; float4 a2:ATTR2; float4 a3:ATTR3; float4 a8:ATTR8; float4 a14:ATTR14;
        VSOutput main(VSInput input) { Out.pos = float4(0);    return Out;}";
        let pixel = "struct PSInput {}; float4 main(PSInput input) : SV_TARGET {
            rsx_tex[0].Sample(uv); rsx_tex[1].Sample(uv); rsx_tex[2].Sample(uv);
            rsx_tex4.Sample(uv); rsx_tex[6].Sample(uv); rsx_tex[7].Sample(uv);
            rsx_tex[9].Sample(uv); rsx_tex[10].Sample(uv); return 1; }";
        let cache = Prepared::<()>::new();
        let mut materials = StageMaterials::default();
        materials.observe("standard", 0x0060_003f, vertex.as_bytes(), pixel.as_bytes());
        let encoded = serde_json::to_vec(&materials).unwrap();
        let pair = motion::shader_pair(vertex, pixel).unwrap();
        for provider in [Off, Dlss, Fsr] {
            let index: StageMaterials = serde_json::from_slice(&encoded).unwrap();
            let recipes = index.for_output(provider).candidates(&cache, true);
            assert_eq!(recipes.len(), 2);
            let opaque = &recipes[0];
            if provider == Off {
                assert_eq!(opaque.state.words[18], 0);
                assert_eq!(opaque.pixel, pixel);
            } else {
                assert_eq!(opaque.state.words[18], 3);
                assert_eq!(opaque.vertex, pair.0);
                assert_eq!(opaque.pixel, pair.1);
            }
            assert_eq!(recipes[1].state.words[18], 0);
            assert_eq!(recipes[1].vertex, vertex);
            assert_eq!(recipes[1].pixel, pixel);
        }
    }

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
        materials.observe("standard", 0x0062_0000, MESH, LIT);
        materials.observe("standard", 0x0062_0000, MESH, LIT);
        materials.observe(
            "standard",
            0x0062_0000,
            MESH,
            b"rsx_tex[7].Sample(rsx_samp[7], uv);",
        );
        materials.observe("standard", 0x0062_0000, b":ATTR0;:ATTR8;", LIT);
        materials.observe(
            "standard",
            0x0062_0000,
            b":ATTR0;:ATTR2;:ATTR8;:ATTR16;",
            LIT,
        );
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
    fn dynamic_states_share_programs_and_only_unseen_recipes_use_the_budget() {
        let mut materials = StageMaterials::default();
        let vertex = b"float4 a0:ATTR0; float4 a8:ATTR8;";
        let pixel = b"rsx_tex[0].Sample(rsx_samp[0], uv);";
        for _ in 0..2 {
            materials.observe("standard", 0x10010, vertex, pixel);
        }
        assert_eq!(materials.bytes, vertex.len() + pixel.len());
        let saved = serde_json::to_vec(&materials).unwrap();
        let restored: StageMaterials = serde_json::from_slice(&saved).unwrap();
        let mut cache = Prepared::new();
        let recipes = restored.candidates(&cache, true);
        assert_eq!(recipes.len(), 3);
        assert_eq!(recipes[0].state.words[13], 519);
        assert_eq!(recipes[1].state.words[12], 0);
        assert_eq!(recipes[2].state.words[5], 1);
        cache.insert(recipes[0].clone(), ());
        assert_eq!(restored.candidates(&cache, true), &recipes[1..]);
        cache.bytes = MAX_SOURCE_BYTES - 4 * recipes[0].bytes();
        assert_eq!(restored.candidates(&cache, true), &recipes[1..2]);
    }

    #[test]
    fn environment_pass_prefers_the_translated_cube_and_respects_space() {
        let mut materials = StageMaterials::default();
        materials.observe(
            "standard",
            0x0062_0000,
            MESH,
            &[LIT, b"rsx_tex[4].Sample"].concat(),
        );
        materials.observe(
            "standard",
            0x0062_0000,
            MESH,
            &[LIT, b"rsx_tex4.Sample"].concat(),
        );
        let mut cache = Prepared::<()>::new();
        let candidates = materials.candidates(&cache, true);
        assert_eq!(candidates.len(), 1);
        assert!(candidates[0].pixel.contains("rsx_tex4.Sample"));
        cache.bytes = MAX_SOURCE_BYTES - 1;
        assert!(materials.candidates(&cache, true).is_empty());
    }
}
