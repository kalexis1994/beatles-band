//! Intermediate scene passes use a simpler set of inputs than the full grade.
//! Even HDR frames can also draw into an ordinary single-color attachment.
use super::super::{MAX_SHADER_BYTES, venues};
use super::{Prepared, Recipe, hdr, packed_depth};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashSet};

const MAX_INTERMEDIATE_BYTES: usize = 6 * 1024 * 1024;
const SCENE_COLOR: u16 = 1 << 6;
const DEPTH: u16 = 1 << 9;
const LIGHT: u16 = 1 << 7;
const INTERMEDIATE_GRADE: u16 = 0x3be0;

#[derive(Default, Serialize, Deserialize)]
pub(in crate::rsx::pipeline_cache) struct IntermediatePasses {
    pairs: BTreeMap<String, BTreeSet<String>>,
    #[serde(skip)]
    bytes: usize,
}

impl IntermediatePasses {
    pub(in crate::rsx::pipeline_cache) fn observe(
        &mut self,
        variation: u64,
        vertex: &[u8],
        pixel: &[u8],
    ) {
        // Limit predictions to the low-feature color and lighting groups.
        // Combinations with additional effect flags stay on the learned path.
        if !matches!((variation >> 16) & 0xff, 0x20 | 0x24)
            || !matches!(variation >> 24, 0..=2 | 0x1000 | 0x1001)
            || variation & 0x7fe1 != 0
        {
            return;
        }
        let (Ok(vertex), Ok(pixel)) = (str::from_utf8(vertex), str::from_utf8(pixel)) else {
            return;
        };
        if venues::scene_state(vertex, false).is_none() || pixel.contains("discard;") {
            return;
        }
        let units = venues::sampled_units(pixel);
        if units & SCENE_COLOR == 0 {
            return;
        }
        let pixel = if units & DEPTH != 0 {
            let Some(depth) = packed_depth::adapt_depth_samples(pixel) else {
                return;
            };
            depth
        } else if units & LIGHT != 0 {
            pixel.to_owned()
        } else {
            return;
        };
        if pixel.len() >= MAX_SHADER_BYTES
            || vertex.len() >= MAX_SHADER_BYTES
            || self.bytes + vertex.len() + pixel.len() > MAX_INTERMEDIATE_BYTES
        {
            return;
        }
        let effects = self.pairs.entry(vertex.to_owned()).or_default();
        if effects.is_empty() {
            self.bytes += vertex.len();
        }
        let size = pixel.len();
        if effects.insert(pixel) {
            self.bytes += size;
        }
    }

    pub(super) fn append<P>(
        &self,
        learned: &Prepared<P>,
        candidates: &mut Vec<Recipe>,
        hdr_output: bool,
        limit: usize,
        mut available: usize,
    ) {
        if self.pairs.is_empty() || candidates.len() >= limit || available == 0 {
            return;
        }
        // Keep learned and full-grade decisions for an identical program pair.
        let mut pending = Vec::new();
        for (vertex, pixels) in &self.pairs {
            let scheduled: HashSet<_> = learned
                .pipelines
                .keys()
                .chain(candidates.iter())
                .filter(|recipe| &recipe.vertex == vertex)
                .map(|recipe| recipe.pixel.as_str())
                .collect();
            for companion in [false, true] {
                if companion && !hdr_output {
                    continue;
                }
                let Some(state) = venues::scene_state(vertex, companion) else {
                    continue;
                };
                for pixel in pixels {
                    if candidates.len() + pending.len() >= limit {
                        break;
                    }
                    if hdr_output
                        && !companion
                        && venues::sampled_units(pixel) != INTERMEDIATE_GRADE
                    {
                        continue;
                    }
                    let pixel = if companion {
                        let Some(light) = hdr::lighting_outputs(pixel) else {
                            continue;
                        };
                        light
                    } else {
                        pixel.clone()
                    };
                    if scheduled.contains(pixel.as_str()) {
                        continue;
                    }
                    let recipe = Recipe {
                        vertex: vertex.clone(),
                        pixel,
                        state,
                    };
                    if recipe.valid() && recipe.bytes() <= available {
                        available -= recipe.bytes();
                        pending.push(recipe);
                    }
                }
            }
        }
        candidates.extend(pending);
    }
}
