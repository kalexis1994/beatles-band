//! Each device owns an append-only vertex buffer. Cache only the original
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

/// On entry, the unused suffix of the mapped buffer. On success, either
/// the next append or an immutable, previously uploaded range.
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
pub struct ResidentMeshes(MeshCache<Stream, Upload>);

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
        if let Some(upload) = self.0.get(stream)
            && upload.range.bytes as usize == bytes
            && upload
                .range
                .offset
                .checked_add(upload.range.bytes)
                .is_some_and(|end| end <= range.offset)
            && upload.references.as_ref() == refs
            && upload.records.as_ref() == source
        {
            *range = upload.range;
            return true;
        }
        if bytes > range.bytes as usize || !unpack::<MASK>(source, first, refs, output) {
            return false;
        }
        // SAFETY: unpack initialized every f32 lane. Arrays have no padding.
        let packed = unsafe { std::slice::from_raw_parts(output.as_ptr().cast::<u8>(), bytes) };
        range.fingerprint = xxhash_rust::xxh3::xxh3_64(packed);
        range.bytes = bytes as u32;
        self.0.insert(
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
    Box::into_raw(Box::new(ResidentMeshes(MeshCache::new(INPUT_BUDGET))))
}

/// Invalidate all offsets before the renderer rewinds a completed buffer.
#[unsafe(no_mangle)]
pub extern "C" fn band_rewind_meshes(cache: Option<&mut ResidentMeshes>) {
    if let Some(cache) = cache {
        cache.0 = MeshCache::new(INPUT_BUDGET);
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
