//! Prebuild exact combinations of translated shaders and fixed render state.
//! Handles belong to one device. Share recipes across builds, but restore
//! the optional driver snapshot only on the matching build and device.
#[allow(unsafe_code)]
mod bridge;
mod catalog;
mod composites;
mod interpreter;
mod library;
mod loading_screen;
mod materials;
mod pixel_interpreter;
mod render_state;
mod storage;
mod venues;
pub(super) use bridge::Session;

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

const MAX_SHADER_BYTES: usize = 256 * 1024;
const MAX_PIPELINES: usize = 4096;
const MAX_SOURCE_BYTES: usize = 128 * 1024 * 1024;

#[repr(C)]
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct PipelineState {
    words: [u32; 32],
    attribute_mask: u32,
}

#[derive(Clone, Debug, Hash, PartialEq, Eq, Serialize, Deserialize)]
struct Recipe {
    state: PipelineState,
    vertex: String,
    pixel: String,
}

impl Recipe {
    fn valid(&self) -> bool {
        self.state.attribute_mask <= u32::from(u16::MAX)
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
    bytes: usize,
}

impl<P> Prepared<P> {
    fn new() -> Self {
        Self {
            pipelines: HashMap::new(),
            bytes: 0,
        }
    }

    fn can_fit(&self, recipe: &Recipe) -> bool {
        self.pipelines.len() < MAX_PIPELINES && recipe.bytes() <= MAX_SOURCE_BYTES - self.bytes
    }

    fn insert(&mut self, recipe: Recipe, pipeline: P) {
        self.bytes += recipe.bytes();
        self.pipelines.insert(recipe, pipeline);
    }
}

#[cfg(test)]
mod tests;
