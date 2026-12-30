//! Learn Vulkan pipeline variants only after a successful driver creation.
//! The renderer owns all handles. A prepared handle transfers to the draw
//! engine exactly once, and a second owner gets a separate pipeline.
#[allow(unsafe_code)]
mod bridge;
mod materials;
mod storage;

use super::cache_writer::CacheWriter;
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, sync::Arc};

const MAX_RECIPES: usize = 1024;
const MAX_BYTES: usize = 48 * 1024 * 1024;
const MAX_SHADER: usize = 256 * 1024;
const TOPOLOGIES: u32 = 5;

#[repr(C)]
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
struct Parameters {
    alpha: [u32; 4],
    fixed: [u32; 31],
    attributes: u32,
    stride: u32,
    format: u32,
    targets: u32,
}

#[derive(Debug, Eq, Hash, PartialEq, Serialize, Deserialize)]
struct Recipe {
    parameters: Parameters,
    vertex: String,
    fragment: String,
}

impl Recipe {
    fn valid(&self) -> bool {
        let p = self.parameters;
        p.attributes <= 16
            && (1..=2048).contains(&p.stride)
            && matches!(p.format, 3 | 10 | 11 | 12)
            && (1..=4).contains(&p.targets)
            && [&self.vertex, &self.fragment]
                .into_iter()
                .all(|s| !s.is_empty() && s.len() < MAX_SHADER && !s.as_bytes().contains(&0))
    }
}

#[derive(Default)]
struct Variants {
    prepared: u32,
    mask: u32,
}

#[derive(Default)]
struct Catalog {
    recipes: HashMap<Arc<Recipe>, Variants>,
    active: HashMap<u32, Arc<Recipe>>,
    bytes: usize,
}

impl Catalog {
    fn insert(&mut self, recipe: Recipe) -> Option<Arc<Recipe>> {
        if let Some((key, _)) = self.recipes.get_key_value(&recipe) {
            return Some(key.clone());
        }
        let bytes = recipe.vertex.len() + recipe.fragment.len();
        if self.recipes.len() >= MAX_RECIPES || bytes > MAX_BYTES - self.bytes || !recipe.valid() {
            return None;
        }
        self.bytes += bytes;
        let key = Arc::new(recipe);
        self.recipes.insert(key.clone(), Variants::default());
        Some(key)
    }

    fn restore(&mut self, recipe: Recipe, topology: u32) {
        if topology < TOPOLOGIES
            && let Some(key) = self.insert(recipe)
            && let Some(entry) = self.recipes.get_mut(&key)
        {
            entry.mask |= 1 << topology;
        }
    }

    fn prepare(&mut self, mut create: impl FnMut(&Recipe, u32) -> u32) -> usize {
        let mut prepared = 0;
        for (recipe, entry) in &mut self.recipes {
            entry.prepared = create(recipe, entry.mask);
            prepared += usize::from(entry.prepared != 0);
        }
        prepared
    }

    fn acquire(&mut self, recipe: Recipe, create: impl FnOnce() -> u32) -> u32 {
        let key = self.insert(recipe);
        let prepared = key
            .as_ref()
            .and_then(|k| self.recipes.get_mut(k))
            .map(|entry| std::mem::take(&mut entry.prepared))
            .unwrap_or_default();
        let handle = if prepared != 0 { prepared } else { create() };
        if handle != 0 {
            // The backend reuses released slot numbers, including for uncached draws.
            self.active.remove(&handle);
            if let Some(key) = key {
                self.active.insert(handle, key);
            }
        }
        handle
    }

    fn record(&mut self, handle: u32, topology: u32, save: impl FnOnce(Arc<Recipe>, u32) -> bool) {
        if topology < TOPOLOGIES
            && let Some(key) = self.active.get(&handle)
            && let Some(entry) = self.recipes.get_mut(key)
            && entry.mask & (1 << topology) == 0
            && save(key.clone(), topology)
        {
            entry.mask |= 1 << topology;
        }
    }
}

struct Session {
    catalog: Catalog,
    writer: CacheWriter<(Arc<Recipe>, u32)>,
}

#[cfg(test)]
mod tests;
