//! The mapped buffer is immutable above the boundary. Stop handing out
//! ranges when it fills, so the two recordings that can still reference it
//! retire naturally while new draws use the transient path.
use super::{INPUT_BUDGET, MeshCache, ResidentMeshes};

pub(super) struct Arena {
    capacity: u32,
    pub(super) boundary: u32,
    draining_since: Option<u64>,
}

#[unsafe(no_mangle)]
pub extern "C" fn band_vk_open_meshes(capacity: u32) -> *mut ResidentMeshes {
    if capacity == 0 || !capacity.is_multiple_of(16) {
        return std::ptr::null_mut();
    }
    Box::into_raw(Box::new(ResidentMeshes {
        uploads: MeshCache::new(INPUT_BUDGET),
        arena: Some(Arena {
            capacity,
            boundary: capacity,
            draining_since: None,
        }),
    }))
}

/// Called before fetching the next draw. A generation advances only after
/// a successful synchronous flush or acquiring a retired command slot.
/// The renderer lends exclusive access to the cache for this call.
#[unsafe(no_mangle)]
pub extern "C" fn band_vk_mesh_boundary(
    cache: &mut ResidentMeshes,
    bytes: u32,
    recording: u64,
    idle: bool,
) -> u32 {
    let Some(arena) = cache.arena.as_mut() else {
        return 0;
    };
    if bytes == 0 || bytes > arena.capacity || !bytes.is_multiple_of(16) {
        return 0;
    }
    if bytes > arena.boundary || arena.draining_since.is_some() {
        let start = *arena.draining_since.get_or_insert(recording);
        if !idle && recording.wrapping_sub(start) < 2 {
            return 0;
        }
        cache.uploads = MeshCache::new(INPUT_BUDGET);
        arena.boundary = arena.capacity;
        arena.draining_since = None;
    }
    arena.boundary
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rsx::vertices::VertexRef;
    use crate::rsx::vertices::interleaved::{POSITION, UV};
    use std::mem::MaybeUninit;

    fn cache() -> Box<ResidentMeshes> {
        // SAFETY: take sole ownership of the newly allocated 128-byte arena.
        unsafe { Box::from_raw(band_vk_open_meshes(128)) }
    }

    fn decode(cache: &mut ResidentMeshes, bytes: u8) -> u32 {
        let boundary = band_vk_mesh_boundary(cache, 64, 5, false);
        let mut range = super::super::VertexRange {
            fingerprint: 99,
            offset: boundary,
            bytes: boundary,
        };
        let refs = [
            VertexRef { index: 0, base: 0 },
            VertexRef { index: 1, base: 0 },
        ];
        let mut output = [MaybeUninit::uninit(); 4];
        assert!(cache.prepare::<{ POSITION | UV }>(
            &[[bytes; 36]; 2],
            0,
            &refs,
            &mut output,
            &mut range
        ));
        assert_eq!(range.fingerprint, 0);
        range.offset
    }

    #[test]
    fn full_buffer_waits_for_both_recordings_and_discards_old_ranges() {
        let mut cache = cache();
        assert_eq!(decode(&mut cache, 1), 64);
        assert_eq!(decode(&mut cache, 2), 0);
        assert_eq!(band_vk_mesh_boundary(&mut cache, 64, 5, false), 0);
        assert_eq!(band_vk_mesh_boundary(&mut cache, 16, 6, false), 0);
        assert_eq!(band_vk_mesh_boundary(&mut cache, 64, 7, false), 128);
        assert_eq!(decode(&mut cache, 2), 64);
    }

    #[test]
    fn idle_renderer_can_reclaim_immediately_but_never_overrun_the_buffer() {
        assert!(band_vk_open_meshes(0).is_null());
        assert!(band_vk_open_meshes(33).is_null());
        let mut cache = cache();
        assert_eq!(decode(&mut cache, 1), 64);
        for request in [0, 63, 144] {
            assert_eq!(band_vk_mesh_boundary(&mut cache, request, 5, true), 0);
        }
        assert_eq!(band_vk_mesh_boundary(&mut cache, 128, 5, false), 0);
        assert_eq!(band_vk_mesh_boundary(&mut cache, 64, 5, false), 0);
        assert_eq!(band_vk_mesh_boundary(&mut cache, 64, 5, true), 128);
    }
}
