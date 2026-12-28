//! Preload bursts of static BC textures. Guest addresses can change on every
//! launch. A content hash only selects candidates, never authorizes reuse.
#[allow(unsafe_code)]
mod bridge;
mod storage;
pub(super) use bridge::Session;

use std::collections::{BTreeMap, HashMap, btree_map};
use xxhash_rust::xxh3::xxh3_64 as content_hash;

const MIN_BURST: usize = 32;
const MAX_ENTRIES: usize = 512;
const MAX_BATCH_BYTES: usize = 24 * 1024 * 1024;
const MAX_UPLOAD_BYTES: usize = 56 * 1024 * 1024;

#[repr(C)]
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
struct Key {
    format: u32,
    width: u32,
    height: u32,
    mip_count: u32,
    content_hash: u64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Layout {
    source_bytes: usize,
    upload_bytes: usize,
}

impl Key {
    /// Restrict preloads to power-of-two, block-compressed 2D surfaces.
    /// Include row and placement padding in the startup upload budget.
    fn layout(self) -> Option<Layout> {
        let block_bytes = match self.format {
            0x86 => 8,
            0x87 | 0x88 => 16,
            _ => return None,
        };
        if ![self.width, self.height]
            .into_iter()
            .all(|d| d.is_power_of_two() && (4..=4096).contains(&d))
            || !(1..=self.width.max(self.height).ilog2() + 1).contains(&self.mip_count)
        {
            return None;
        }
        let mut source_bytes = 0;
        let mut upload_bytes = 0;
        for level in 0..self.mip_count {
            let row_bytes = (self.width >> level).div_ceil(4).max(1) as usize * block_bytes;
            let rows = (self.height >> level).div_ceil(4).max(1) as usize;
            source_bytes += row_bytes * rows;
            upload_bytes += (row_bytes.next_multiple_of(256) * rows).next_multiple_of(512);
        }
        Some(Layout {
            source_bytes,
            upload_bytes,
        })
    }
}

#[derive(Default)]
struct Batch {
    images: BTreeMap<Key, Vec<u8>>,
    bytes: usize,
}

impl Batch {
    fn record(&mut self, key: Key, source: &[u8]) {
        if self.images.len() < MAX_ENTRIES
            && source.len() <= MAX_BATCH_BYTES - self.bytes
            && let btree_map::Entry::Vacant(entry) = self.images.entry(key)
        {
            self.bytes += source.len();
            entry.insert(source.to_vec());
        }
    }
}

struct Prepared<T> {
    images: HashMap<Key, (Vec<u8>, T)>,
    upload_bytes: usize,
}

impl<T> Prepared<T> {
    fn new() -> Self {
        Self {
            images: HashMap::new(),
            upload_bytes: 0,
        }
    }

    fn insert(
        &mut self,
        key: Key,
        source: Vec<u8>,
        create: impl FnOnce(&Key, &[u8], usize) -> Option<T>,
    ) {
        let Some(layout) = key.layout() else { return };
        if source.len() != layout.source_bytes
            || self.images.len() >= MAX_ENTRIES
            || layout.upload_bytes > MAX_UPLOAD_BYTES - self.upload_bytes
            || self.images.contains_key(&key)
        {
            return;
        }
        if let Some(texture) = create(&key, &source, layout.upload_bytes) {
            self.upload_bytes += layout.upload_bytes;
            self.images.insert(key, (source, texture));
        }
    }

    fn find(&self, key: &Key, source: &[u8]) -> Option<&T> {
        let (expected, texture) = self.images.get(key)?;
        (source == expected).then_some(texture)
    }
}

#[cfg(test)]
mod tests;
