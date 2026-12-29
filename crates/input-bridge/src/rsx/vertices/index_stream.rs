//! Decode contiguous 16-bit draws in first-use order. Cache the original
//! big-endian bytes with the remap so a reused guest allocation is safe.
use super::{INDEX_SLOTS, VertexRef, mesh_cache::MeshCache};
use std::{cell::RefCell, mem::MaybeUninit};

type Index = [u8; 2];
#[derive(PartialEq, Eq, Hash, Clone, Copy)]
struct StreamKey {
    address: usize,
    base: u32,
    restart: u32,
    count: usize,
}

struct Remapped {
    source: Box<[Index]>,
    vertices: Box<[VertexRef]>,
    indices: Box<[u32]>,
    bounds: [VertexRef; 2],
}

thread_local! {
    static STREAMS: RefCell<MeshCache<StreamKey, Remapped>> =
        RefCell::new(MeshCache::new(8 << 20));
}

fn decode(source: &[Index], base: u32, restart: u32) -> Option<Remapped> {
    INDEX_SLOTS.with_borrow_mut(|remap| {
        let generation = remap.begin();
        let mut vertices = Vec::with_capacity(source.len().min(65536));
        let mut indices = Vec::with_capacity(source.len());
        let (mut first, mut last) = (u32::MAX, 0);
        for bytes in source {
            let index = u32::from(u16::from_be_bytes(*bytes));
            if index == restart {
                return None;
            }
            let entry = &mut remap.slots[index as usize];
            if *entry < generation {
                *entry = generation | vertices.len() as u32;
                vertices.push(VertexRef { index, base });
                // Resolve the base before taking extrema because RSX wraps at 20 bits.
                let element = index.wrapping_add(base) & 0x000f_ffff;
                first = first.min(element);
                last = last.max(element);
            }
            indices.push(*entry & 0xffff);
        }
        Some(Remapped {
            source: source.into(),
            vertices: vertices.into_boxed_slice(),
            indices: indices.into_boxed_slice(),
            bounds: [first, last].map(|index| VertexRef { index, base: 0 }),
        })
    })
}

fn prepare(
    source: &[Index],
    base: u32,
    restart: u32,
    vertices: &mut [MaybeUninit<VertexRef>],
    indices: &mut [MaybeUninit<u32>],
) -> Option<(u32, [VertexRef; 2])> {
    let key = StreamKey {
        address: source.as_ptr() as usize,
        base,
        restart,
        count: source.len(),
    };
    let mut copy = |entry: &Remapped| {
        vertices[..entry.vertices.len()].write_copy_of_slice(&entry.vertices);
        indices.write_copy_of_slice(&entry.indices);
        (entry.vertices.len() as u32, entry.bounds)
    };
    STREAMS.with_borrow_mut(|streams| {
        if let Some(entry) = streams.get(key)
            && entry.source.as_ref() == source
        {
            return Some(copy(entry));
        }
        let entry = decode(source, base, restart)?;
        let unique = copy(&entry);
        let bytes =
            size_of_val(source) + size_of_val(&*entry.indices) + size_of_val(&*entry.vertices);
        streams.insert(key, bytes, entry);
        Some(unique)
    })
}

/// # Safety
/// The caller provides a single readable index stream and two disjoint
/// writable SDK arrays for the full count plus two separate range endpoints.
/// Zero leaves all outputs untouched. Bounds apply only to plain fetches.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn band_prepare_indices(
    source: *const Index,
    count: u32,
    base: u32,
    restart: u32,
    vertices: *mut MaybeUninit<VertexRef>,
    indices: *mut MaybeUninit<u32>,
    bounds: &mut MaybeUninit<[VertexRef; 2]>,
) -> u32 {
    if !(96..=65536).contains(&count)
        || source.is_null()
        || vertices.is_null()
        || !vertices.is_aligned()
        || indices.is_null()
        || !indices.is_aligned()
    {
        return 0;
    }
    let count = count as usize;
    // SAFETY: the adapter verified both capacities and the complete mapping.
    let (source, vertices, indices) = unsafe {
        (
            std::slice::from_raw_parts(source, count),
            std::slice::from_raw_parts_mut(vertices, count),
            std::slice::from_raw_parts_mut(indices, count),
        )
    };
    let Some((count, endpoints)) = prepare(source, base, restart, vertices, indices) else {
        return 0;
    };
    bounds.write(endpoints);
    count
}

#[cfg(test)]
mod tests;
