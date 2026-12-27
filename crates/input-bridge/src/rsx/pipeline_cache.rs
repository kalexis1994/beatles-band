//! Prebuild exact combinations of translated shaders and fixed render state.
//! GPU handles belong to one renderer lifetime. Disk entries are device independent.
#[allow(unsafe_code)]
mod bridge;
mod loading_screen;
mod storage;
pub(super) use bridge::Session;

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

const MAX_SHADER_BYTES: usize = 256 * 1024;
const MAX_PIPELINES: usize = 1024;
const MAX_SOURCE_BYTES: usize = 64 * 1024 * 1024;

#[repr(C)]
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct PipelineState {
    words: [u32; 32],
    attribute_mask: u32,
}

#[derive(Debug, Hash, PartialEq, Eq, Serialize, Deserialize)]
struct Recipe {
    state: PipelineState,
    vertex: String,
    pixel: String,
}

impl Recipe {
    fn valid(&self) -> bool {
        self.state.attribute_mask <= u16::MAX.into()
            && [&self.vertex, &self.pixel].into_iter().all(|text| {
                !text.is_empty() && text.len() < MAX_SHADER_BYTES && !text.contains('\0')
            })
    }

    fn bytes(&self) -> usize {
        self.vertex.len() + self.pixel.len()
    }
}

struct Prepared<P> {
    pipelines: HashMap<Recipe, P>,
    queued: usize,
    bytes: usize,
}

impl<P> Prepared<P> {
    fn new() -> Self {
        Self {
            pipelines: HashMap::new(),
            queued: 0,
            bytes: 0,
        }
    }

    fn can_fit(&self, recipe: &Recipe) -> bool {
        self.pipelines.len() + self.queued < MAX_PIPELINES
            && recipe.bytes() <= MAX_SOURCE_BYTES - self.bytes
    }

    fn insert(&mut self, recipe: Recipe, pipeline: P) {
        self.bytes += recipe.bytes();
        self.pipelines.insert(recipe, pipeline);
    }
}

#[cfg(test)]
mod tests;
