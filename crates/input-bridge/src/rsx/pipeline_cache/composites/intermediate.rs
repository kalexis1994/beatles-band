//! Intermediate scene passes use a simpler set of inputs than the full grade.
//! Even HDR frames can also draw into an ordinary single-color attachment.
use super::super::{MAX_SHADER_BYTES, venues};
use super::{Prepared, Recipe, hdr, packed_depth, reduced};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

const MAX_INTERMEDIATE_BYTES: usize = 6 * 1024 * 1024;
const DEPTH: u16 = 1 << 9;
const INTERMEDIATE_GRADE: u16 = 0x3be0;

#[derive(Default, Serialize, Deserialize)]
pub(in crate::rsx::pipeline_cache) struct IntermediatePasses {
    pairs: BTreeMap<String, BTreeMap<String, reduced::Tier>>,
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
        let (Ok(vertex), Ok(pixel)) = (str::from_utf8(vertex), str::from_utf8(pixel)) else {
            return;
        };
        if venues::scene_state(vertex, false).is_none() || pixel.contains("discard;") {
            return;
        }
        let units = venues::sampled_units(pixel);
        let Some(tier) = reduced::classify(variation, units) else {
            return;
        };
        let pixel = if units & DEPTH != 0 {
            let Some(depth) = packed_depth::adapt_depth_samples(pixel) else {
                return;
            };
            if tier == reduced::Tier::Base
                && variation & 0x8000 == 0
                && reduced::needs_native_sample(units)
            {
                self.insert(vertex, pixel.to_owned(), reduced::Tier::Extended);
            }
            depth
        } else {
            pixel.to_owned()
        };
        self.insert(vertex, pixel, tier);
    }

    fn insert(&mut self, vertex: &str, pixel: String, tier: reduced::Tier) {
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
        effects
            .entry(pixel)
            .and_modify(|stored| *stored = (*stored).min(tier))
            .or_insert_with(|| {
                self.bytes += size;
                tier
            });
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
        let scheduled: HashSet<_> = learned
            .pipelines
            .keys()
            .chain(candidates.iter())
            .map(|recipe| (recipe.vertex.as_str(), recipe.pixel.as_str()))
            .collect();
        let mut pending = Vec::new();
        for (vertex, source, companion) in self.ranked(hdr_output) {
            if candidates.len() + pending.len() >= limit {
                break;
            }
            let Some(state) = venues::scene_state(vertex, companion) else {
                continue;
            };
            let pixel = if companion {
                let Some(light) = hdr::lighting_outputs(source) else {
                    continue;
                };
                light
            } else {
                source.to_owned()
            };
            // Keep learned and full-grade decisions for an identical program pair.
            if scheduled.contains(&(vertex, pixel.as_str())) {
                continue;
            }
            let recipe = Recipe {
                vertex: vertex.to_owned(),
                pixel,
                state,
            };
            if recipe.valid() && recipe.bytes() <= available {
                available -= recipe.bytes();
                pending.push(recipe);
            }
        }
        candidates.extend(pending);
    }

    /// Preserve the base passes when the remaining slots cannot fit every
    /// effect. Bucket only references until the output and budget are known.
    fn ranked(&self, hdr_output: bool) -> impl Iterator<Item = (&str, &str, bool)> {
        let mut base = Vec::new();
        let mut extended = Vec::new();
        for (vertex, pixels) in &self.pairs {
            for companion in [false, true] {
                if companion && !hdr_output {
                    continue;
                }
                for (pixel, tier) in pixels {
                    if hdr_output
                        && !companion
                        && venues::sampled_units(pixel) != INTERMEDIATE_GRADE
                    {
                        continue;
                    }
                    let group = match tier {
                        reduced::Tier::Base => &mut base,
                        reduced::Tier::Extended => &mut extended,
                    };
                    group.push((vertex.as_str(), pixel.as_str(), companion));
                }
            }
        }
        base.into_iter().chain(extended)
    }
}
