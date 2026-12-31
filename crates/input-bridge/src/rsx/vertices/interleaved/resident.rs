//! Meshes grow down from the end of the device vertex buffer. Cache the original
//! inputs, the motion fingerprint and a range in the current allocation.
//! Eviction forgets a range but never releases bytes still in use by the GPU.
use super::super::mesh_cache::MeshCache;
use super::{Attribute, Record, VertexRef, unpack};
use std::mem::MaybeUninit;

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
struct Stream {
    address: usize,
    first: u32,
    mask: u32,
    count: usize,
}

/// On entry, offset is the lower bound of the immutable mesh region and
/// bytes is the remaining gap above the transient stream. On return, a
/// lower offset requests a new upload. Hits never move the lower bound.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VertexRange {
    fingerprint: u64,
    offset: u32,
    bytes: u32,
}

struct Upload {
    records: Box<[Record]>,
    references: Box<[VertexRef]>,
    range: VertexRange,
}

const INPUT_BUDGET: usize = 16 << 20;
mod vulkan;

pub struct ResidentMeshes {
    uploads: MeshCache<Stream, Upload>,
    arena: Option<vulkan::Arena>,
}

impl ResidentMeshes {
    pub(super) fn prepare<const MASK: u32>(
        &mut self,
        source: &[Record],
        first: u32,
        refs: &[VertexRef],
        output: &mut [MaybeUninit<Attribute>],
        range: &mut VertexRange,
    ) -> bool {
        let stream = Stream {
            address: source.as_ptr() as usize,
            first,
            mask: MASK,
            count: refs.len(),
        };
        let bytes = size_of_val(output);
        if let Some(upload) = self.uploads.get(stream)
            && upload.range.bytes as usize == bytes
            && upload.range.offset >= range.offset
            && upload.references.as_ref() == refs
            && upload.records.as_ref() == source
        {
            *range = upload.range;
            return true;
        }
        let Some(offset) = u32::try_from(bytes)
            .ok()
            .and_then(|size| range.offset.checked_sub(size))
        else {
            return false;
        };
        if bytes > range.bytes as usize || !unpack::<MASK>(source, first, refs, output) {
            return false;
        }
        if let Some(arena) = &mut self.arena {
            // Vulkan decodes straight into the reserved slice. Only commit
            // its bytes after a complete decode, never on a cache hit.
            arena.boundary = offset;
            range.fingerprint = 0;
        } else {
            // SAFETY: unpack initialized every f32 lane. Arrays have no padding.
            let packed = unsafe { std::slice::from_raw_parts(output.as_ptr().cast::<u8>(), bytes) };
            range.fingerprint = xxhash_rust::xxh3::xxh3_64(packed);
        }
        range.offset = offset;
        range.bytes = bytes as u32;
        self.uploads.insert(
            stream,
            size_of_val(source) + size_of_val(refs),
            Upload {
                records: source.into(),
                references: refs.into(),
                range: *range,
            },
        );
        true
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn band_open_meshes() -> *mut ResidentMeshes {
    Box::into_raw(Box::new(ResidentMeshes {
        uploads: MeshCache::new(INPUT_BUDGET),
        arena: None,
    }))
}

/// Invalidate all offsets before the renderer rewinds a completed buffer.
#[unsafe(no_mangle)]
pub extern "C" fn band_rewind_meshes(cache: Option<&mut ResidentMeshes>) {
    if let Some(cache) = cache {
        cache.uploads = MeshCache::new(INPUT_BUDGET);
    }
}

/// # Safety
/// The device returns its unique handle from band_open_meshes exactly once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn band_close_meshes(cache: *mut ResidentMeshes) {
    if !cache.is_null() {
        // SAFETY: the renderer relinquishes ownership on device shutdown.
        drop(unsafe { Box::from_raw(cache) });
    }
}

#[cfg(test)]
mod tests;
