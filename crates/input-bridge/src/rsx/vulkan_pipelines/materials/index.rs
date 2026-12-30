//! A private, disposable index of sources generated on this machine. Vulkan
//! driver binaries and device-specific SPIR-V caches remain independent.
use super::{MAX_BYTES, MAX_RECIPES, Recipe, TOPOLOGIES, disc};
use std::{
    fs,
    io::{self, Read},
    path::{Path, PathBuf},
};
use xxhash_rust::xxh3::xxh3_128;

const MAX_INDEX: usize = MAX_BYTES * 2;
const HEADER: usize = 32;

pub(super) struct Index {
    path: PathBuf,
    identity: u128,
}

impl Index {
    pub(super) fn new(cache: &Path, parts: &[disc::Part], plan: &str) -> Option<Self> {
        let engine = fs::metadata(std::env::current_exe().ok()?).ok()?;
        let identity =
            serde_json::to_vec(&(parts, plan, engine.len(), engine.modified().ok()?)).ok()?;
        Some(Self {
            path: cache.join("vulkan-materials-v1.index"),
            identity: xxh3_128(&identity),
        })
    }

    pub(super) fn load(&self) -> Option<Vec<(Recipe, u32)>> {
        let file = fs::File::open(&self.path).ok()?;
        let mut bytes = Vec::new();
        file.take((MAX_INDEX + 1) as u64)
            .read_to_end(&mut bytes)
            .ok()?;
        if bytes.len() <= HEADER
            || bytes.len() > MAX_INDEX
            || bytes[..16] != self.identity.to_le_bytes()
        {
            return None;
        }
        let payload = &bytes[HEADER..];
        if bytes[16..HEADER] != xxh3_128(payload).to_le_bytes() {
            return None;
        }
        let recipes: Vec<(Recipe, u32)> = serde_json::from_slice(payload).ok()?;
        if recipes.is_empty()
            || recipes.len() > MAX_RECIPES
            || recipes
                .iter()
                .any(|(recipe, t)| !recipe.valid() || *t >= TOPOLOGIES)
        {
            return None;
        }
        Some(recipes)
    }

    pub(super) fn save(&self, recipes: &[(Recipe, u32)]) -> io::Result<()> {
        let mut bytes = vec![0; HEADER];
        serde_json::to_writer(&mut bytes, recipes)?;
        if bytes.len() > MAX_INDEX {
            return Err(io::Error::other("Vulkan material index exceeds budget"));
        }
        let checksum = xxh3_128(&bytes[HEADER..]);
        bytes[..16].copy_from_slice(&self.identity.to_le_bytes());
        bytes[16..HEADER].copy_from_slice(&checksum.to_le_bytes());
        let temporary = self
            .path
            .with_extension(format!("{}.part", std::process::id()));
        fs::write(&temporary, bytes)?;
        fs::rename(temporary, &self.path)
    }
}
