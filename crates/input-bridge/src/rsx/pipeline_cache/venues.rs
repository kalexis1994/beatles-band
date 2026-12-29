//! Disc and imported venues share materials. Store each translated program pair
//! once alongside the possible fixed states for its pass.
//! A live hit still requires the entire key.
mod passes;
mod warmup;
use super::{MAX_PIPELINES, MAX_SOURCE_BYTES, Prepared, Recipe};
use crate::rsx::{hdr, motion, packed_depth};
use passes::Pass;
pub(super) use passes::{needs_lit_cutout, sampled_units};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
pub(super) use warmup::ImportWarmup;

const MAX_CATALOG_BYTES: usize = 24 * 1024 * 1024;

/// One fixed state may be used in both catalogs. Disc use always wins,
/// even if the import-only variation was indexed first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum Usage {
    Disc,
    ImportOnly,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
enum Binding {
    Color(Usage),
    Companion,
}

type PixelPasses = BTreeMap<String, BTreeMap<Pass, Binding>>;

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
    pairs: BTreeMap<String, PixelPasses>,
    #[serde(skip)]
    bytes: usize,
    // Device settings never enter the reusable disc index.
    #[serde(skip)]
    motion: bool,
    #[serde(skip)]
    hdr: bool,
}

impl StageMaterials {
    pub(super) fn opaque_programs(&self) -> impl Iterator<Item = (&str, &str)> {
        self.pairs.iter().flat_map(|(vertex, pixels)| {
            pixels
                .iter()
                .filter(|(_, passes)| passes.keys().any(|pass| pass.writes_motion()))
                .map(move |(pixel, _)| (vertex.as_str(), pixel.as_str()))
        })
    }

    pub(super) fn for_output(
        mut self,
        provider: crate::display::Reconstruction,
        hdr: bool,
    ) -> Self {
        self.hdr = hdr;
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
        if family == "depthvolume" {
            let pass = match (variation, mask) {
                (0, 1) => Pass::FrontCulledVolume,
                (2, 0x109) => Pass::TwoSidedVolume,
                _ => return,
            };
            if sampled_units(pixel) == 0x1a20
                && let Some(depth) = packed_depth::adapt_depth_samples(pixel)
            {
                self.insert(vertex, &depth, &[pass], Binding::Color(Usage::Disc));
            }
            return;
        }
        let imported = Pass::matching(family, variation, mask, pixel);
        self.insert(vertex, pixel, imported, Binding::Color(Usage::ImportOnly));
        let disc = Pass::disc(family, variation, mask, pixel);
        self.insert(vertex, pixel, disc, Binding::Color(Usage::Disc));
        let layers = Pass::color_layers(family, variation, mask, pixel);
        self.insert(vertex, pixel, layers, Binding::Color(Usage::Disc));
        let lighting = Pass::lighting_layers(family, variation, mask, pixel);
        if !lighting.is_empty()
            && let Some(adapted) = hdr::lighting_outputs(pixel)
        {
            self.insert(vertex, &adapted, lighting, Binding::Companion);
        }
    }

    fn insert(&mut self, vertex: &str, pixel: &str, passes: &[Pass], binding: Binding) {
        if passes.is_empty() {
            return;
        }
        let existing = self.pairs.get(vertex);
        let additional = match existing {
            None => vertex.len() + pixel.len(),
            Some(pixels) if pixels.contains_key(pixel) => 0,
            Some(_) => pixel.len(),
        };
        if self.bytes + additional > MAX_CATALOG_BYTES {
            return;
        }
        let pixels = self.pairs.entry(vertex.to_owned()).or_default();
        let stored = pixels.entry(pixel.to_owned()).or_default();
        self.bytes += additional;
        for &pass in passes {
            if matches!(binding, Binding::Color(Usage::ImportOnly)) {
                stored.entry(pass).or_insert(binding);
            } else {
                stored.insert(pass, binding);
            }
        }
    }

    /// Reserve at least one twelfth for composites and half for live misses.
    /// The first import after startup has its own budget against the live cache.
    pub(super) fn candidates<P>(&self, learned: &Prepared<P>, usage: Usage) -> Vec<Recipe> {
        let divisor = match usage {
            Usage::Disc => 4,
            Usage::ImportOnly => 6,
        };
        self.within_budget(learned, usage, divisor)
    }

    fn within_budget<P>(&self, learned: &Prepared<P>, usage: Usage, divisor: usize) -> Vec<Recipe> {
        let mut candidates = Vec::new();
        let limit = (MAX_PIPELINES - learned.pipelines.len()) / divisor;
        let mut available = (MAX_SOURCE_BYTES - learned.bytes) / divisor;
        for (vertex, pixels) in &self.pairs {
            let Some(mask) = attribute_mask(vertex) else {
                continue;
            };
            for (pixel, passes) in pixels {
                for (pass, &binding) in passes {
                    let pass_usage = match binding {
                        Binding::Color(usage) => usage,
                        Binding::Companion if self.hdr => Usage::Disc,
                        Binding::Companion => continue,
                    };
                    if pass_usage != usage {
                        continue;
                    }
                    if candidates.len() >= limit {
                        return candidates;
                    }
                    let mut state = pass.state(mask);
                    if matches!(binding, Binding::Companion) {
                        state.words[18] = 2;
                    }
                    // Only opaque depth-writing geometry exports velocity.
                    // Unsupported pairs keep their original single-target layout.
                    let (vertex, pixel) = if self.motion
                        && pass.writes_motion()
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

/// Packed-depth scene filters use a position/UV quad and a single guest
/// color attachment. The port may also bind a companion lighting target.
pub(super) fn scene_state(vertex: &str, companion: bool) -> Option<super::PipelineState> {
    let mask = attribute_mask(vertex)?;
    if mask != 0x101 {
        return None;
    }
    let mut state = Pass::Composite.state(mask);
    if companion {
        state.words[18] = 2; // BAND_COLOR_AND_LIGHTING
    }
    Some(state)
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
    fn shared_cutout_loads_the_correct_attachments_for_each_display() {
        let mut materials = StageMaterials::default();
        let vertex = b":ATTR0;:ATTR8;";
        let pixel = "float4 main(PSInput input) : SV_TARGET { float4 color = rsx_tex[0].Sample(uv); if (!(color.a > _rsx_alpha_ref)) discard; return color; }";
        materials.observe("standard", 0x0401_0010, vertex, pixel.as_bytes());
        let saved = serde_json::to_vec(&materials).unwrap();
        for hdr in [false, true] {
            let restored: StageMaterials = serde_json::from_slice(&saved).unwrap();
            let index = restored.for_output(crate::display::Reconstruction::Off, hdr);
            let mut learned = Prepared::new();
            let recipes = index.candidates(&learned, Usage::Disc);
            assert_eq!(recipes.len(), 1 + usize::from(hdr));
            for recipe in recipes {
                let companion = recipe.state.words[18] == 2;
                assert_eq!(recipe.pixel.contains("band_color("), companion);
                assert_eq!(recipe.state.words[0..2], [1, 0x204]);
                assert_eq!(recipe.state.words[11..14], [0, 0, 0]);
                assert_eq!(recipe.state.words[17], 0x10101);
                learned.insert(recipe, ());
            }
            assert!(index.candidates(&learned, Usage::Disc).is_empty());
        }
    }

    #[test]
    fn depth_volumes_cull_front_faces_or_draw_both_sides() {
        let mut materials = StageMaterials::default();
        let pixel = b"PSOutput main(PSInput input) {\nrsx_tex[5].Sample(uv); rsx_tex[11].Sample(uv); rsx_tex[12].Sample(uv);\n{ float4 _v = rsx_tex[9].Sample(rsx_samp[9], uv); r[1].xyz = _v.xyz; }\nfloor(dot(a,b)); }";
        materials.observe("depthvolume", 0, b":ATTR0;", pixel);
        materials.observe("depthvolume", 2, b":ATTR0;:ATTR3;:ATTR8;", pixel);
        materials.observe("depthvolume", 0, b":ATTR0;:ATTR8;", pixel);
        let recipes = materials.candidates(&Prepared::<()>::new(), Usage::Disc);
        assert_eq!(recipes.len(), 2);
        for recipe in recipes {
            let faces = if recipe.state.attribute_mask == 1 {
                [1, 0x404]
            } else {
                [0, 0]
            };
            assert_eq!(recipe.state.words[14..16], faces);
            assert_eq!(recipe.state.words[4..7], [1, 1, 1]);
            assert!(recipe.pixel.contains("band_sample_depth("));
        }
    }

    #[test]
    fn disc_geometry_promotes_an_import_pass_in_either_scan_order() {
        let vertex = b":ATTR0;:ATTR1;:ATTR2;:ATTR7;:ATTR8;:ATTR14;";
        let pixel = b"float4 t1 : SV_TARGET1; rsx_tex[0].Sample(uv); rsx_tex[1].Sample(uv); rsx_tex[2].Sample(uv);";
        for order in [[0x0042_0000, 0x0040_4000], [0x0040_4000, 0x0042_0000]] {
            let mut materials = StageMaterials::default();
            for variation in order {
                materials.observe("standard", variation, vertex, pixel);
                materials.observe("standard", variation, MESH, LIT);
            }
            let mut cache = Prepared::new();
            let recipes = materials.candidates(&cache, Usage::Disc);
            assert_eq!(recipes.len(), 3);
            assert!(materials.candidates(&cache, Usage::ImportOnly).is_empty());
            let mesh: Vec<_> = recipes
                .iter()
                .filter(|r| r.state.attribute_mask == 0x4187)
                .collect();
            assert_eq!(mesh.len(), 2);
            assert_eq!(mesh[0].state.words[14..16], [1, 0x405]);
            assert_eq!(mesh[1].state.words[14..16], [0, 0]);
            cache.insert(mesh[0].clone(), ());
            assert_eq!(materials.candidates(&cache, Usage::Disc).len(), 2);
            cache.bytes = MAX_SOURCE_BYTES - 1;
            assert!(materials.candidates(&cache, Usage::Disc).is_empty());
        }
    }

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
            let recipes = index
                .for_output(provider, false)
                .candidates(&cache, Usage::ImportOnly);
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
    fn shared_lighting_survives_the_index_without_a_song_recipe() {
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
        assert!(restored.candidates(&cache, Usage::ImportOnly).is_empty());
        let recipes = restored.candidates(&cache, Usage::Disc);
        assert_eq!(recipes.len(), 1);
        assert_eq!(recipes[0].state.attribute_mask, 0x10d);
        assert_eq!(recipes[0].state.words[13], 0x201);
        assert_eq!(recipes[0].pixel.as_bytes(), LIT);
        let mut blended = recipes[0].clone();
        blended.state.words[4] = 1;
        cache.insert(blended, ());
        assert_eq!(restored.candidates(&cache, Usage::Disc), recipes);
        cache.insert(recipes[0].clone(), ());
        assert!(restored.candidates(&cache, Usage::Disc).is_empty());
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
        let recipes = restored.candidates(&cache, Usage::ImportOnly);
        assert_eq!(recipes.len(), 3);
        assert_eq!(recipes[0].state.words[13], 519);
        assert_eq!(recipes[1].state.words[12], 0);
        assert_eq!(recipes[2].state.words[5], 1);
        cache.insert(recipes[0].clone(), ());
        assert_eq!(
            restored.candidates(&cache, Usage::ImportOnly),
            &recipes[1..]
        );
        cache.bytes = MAX_SOURCE_BYTES - 6 * recipes[0].bytes();
        assert_eq!(
            restored.candidates(&cache, Usage::ImportOnly),
            &recipes[1..2]
        );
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
        let candidates = materials.candidates(&cache, Usage::Disc);
        assert_eq!(candidates.len(), 1);
        assert!(candidates[0].pixel.contains("rsx_tex4.Sample"));
        cache.bytes = MAX_SOURCE_BYTES - 1;
        assert!(materials.candidates(&cache, Usage::Disc).is_empty());
    }
}
