//! Indexed stage meshes usually share one base and use 16-bit indices.
//! Preserve the SDK's first-use order without hashing every triangle corner.
mod index_stream;
mod interleaved;
mod mesh_cache;
use std::{cell::RefCell, mem::MaybeUninit};

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VertexRef {
    index: u32,
    base: u32,
}

const INDEX_COUNT: usize = 1 << 16;
// Each slot packs a draw generation and a dense 16-bit index. Starting a
// new draw is constant time except when the generation counter wraps.
struct Remap {
    slots: Vec<u32>,
    generation: u32,
}

impl Remap {
    fn begin(&mut self) -> u32 {
        self.generation = self.generation.wrapping_add(1 << 16);
        if self.generation == 0 {
            self.slots.fill(0);
            self.generation = 1 << 16;
        }
        self.generation
    }
}

thread_local! {
    static INDEX_SLOTS: RefCell<Remap> = RefCell::new(Remap {
        slots: vec![0; INDEX_COUNT], generation: 0,
    });
}

fn compact(vertices: &mut [VertexRef], indices: &mut [MaybeUninit<u32>]) -> Option<u32> {
    let base = vertices.first()?.base;
    // The native fallback must see untouched arrays for mixed bases or
    // wider indices. Validate the complete draw before changing either.
    if indices.len() != vertices.len()
        || vertices
            .iter()
            .any(|v| v.base != base || v.index >= INDEX_COUNT as u32)
    {
        return None;
    }
    INDEX_SLOTS.with_borrow_mut(|remap| {
        let generation = remap.begin();
        let mut used = 0;
        for (position, output) in indices.iter_mut().enumerate() {
            let vertex = vertices[position];
            let entry = &mut remap.slots[vertex.index as usize];
            if *entry < generation {
                vertices[used] = vertex;
                *entry = generation | used as u32;
                used += 1;
            }
            output.write(*entry & 0xffff);
        }
        Some(used as u32)
    })
}

/// # Safety
/// The SDK owns disjoint vertex and output arrays, exclusive for this call.
/// Only the vertex array must be initialized on entry.
/// Zero requests the original implementation, including its capacity growth.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn band_compact_vertices(
    vertices: *mut VertexRef,
    count: u32,
    indices: *mut MaybeUninit<u32>,
    capacity: u32,
) -> u32 {
    if count == 0
        || count > capacity
        || vertices.is_null()
        || !vertices.is_aligned()
        || indices.is_null()
        || !indices.is_aligned()
        || count as usize > isize::MAX as usize / size_of::<VertexRef>()
    {
        return 0;
    }
    // SAFETY: both spans are exclusive and the checked count fits both allocations.
    let (vertices, indices) = unsafe {
        (
            std::slice::from_raw_parts_mut(vertices, count as usize),
            std::slice::from_raw_parts_mut(indices, count as usize),
        )
    };
    compact(vertices, indices).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dense_indices_reconstruct_each_draw_even_with_reused_slots() {
        assert_eq!(size_of::<VertexRef>(), 8);
        for (base, ids) in [(3, [65535, 2, 0, 2, 0, 9]), (0, [0, 9, 2, 2, 65535, 0])] {
            let original = ids.map(|index| VertexRef { index, base });
            let mut vertices = original;
            let mut indices = [MaybeUninit::uninit(); 6];
            assert_eq!(compact(&mut vertices, &mut indices), Some(4));
            // SAFETY: successful compaction writes every output index.
            let indices = indices.map(|index| unsafe { index.assume_init() });
            assert_eq!(indices.map(|i| vertices[i as usize]), original);
            assert_eq!(vertices[..3], original[..3]);
        }
    }

    #[test]
    fn generation_wrap_cannot_reuse_a_previous_draws_indices() {
        INDEX_SLOTS.with_borrow_mut(|remap| {
            remap.generation = 0xffff_0000;
            remap.slots[123] = 0x1_ffff;
        });
        let mut vertices = [VertexRef {
            base: 9,
            index: 123,
        }; 2];
        let mut indices = [MaybeUninit::uninit(); 2];
        assert_eq!(compact(&mut vertices, &mut indices), Some(1));
        // SAFETY: the successful remap initialized both indices.
        assert_eq!(indices.map(|i| unsafe { i.assume_init() }), [0, 0]);
    }

    #[test]
    fn unsupported_draws_leave_both_sdk_buffers_untouched() {
        let first = VertexRef { base: 0, index: 2 };
        for last in [
            VertexRef { base: 1, ..first },
            VertexRef {
                index: 65536,
                ..first
            },
        ] {
            let mut vertices = [first, first, last];
            let mut indices = [MaybeUninit::new(13); 3];
            assert_eq!(compact(&mut vertices, &mut indices), None);
            // SAFETY: the arrays are distinct and valid. The short capacity
            // forces fallback before any writes.
            unsafe {
                assert_eq!(
                    band_compact_vertices(vertices.as_mut_ptr(), 3, indices.as_mut_ptr(), 2),
                    0
                );
            }
            assert_eq!(vertices, [first, first, last]);
            // SAFETY: the caller initialized every entry.
            assert_eq!(indices.map(|i| unsafe { i.assume_init() }), [13; 3]);
        }
    }
}
