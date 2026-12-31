//! Immutable material bindings live only for the current descriptor pool
//! recording. The two dynamic uniform offsets belong to the draw, not the key.

const SLOTS: usize = 128;

#[repr(C)]
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct Material {
    views: [u64; 16],
    samplers: [u64; 16],
    buffer: u64,
    vertex_bytes: u32,
    pixel_bytes: u32,
    cube_mask: u32,
    active_mask: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Entry {
    material: Material,
    recording: u64,
    descriptor: u64,
}

impl Material {
    fn index(&self) -> usize {
        // Ignore inactive slots in the hash. The full equality check below
        // still compares every resolved view and sampler, including dummies.
        let mut hash = u64::from(self.vertex_bytes) << 32 | u64::from(self.pixel_bytes);
        let mut active = self.active_mask & 0xffff;
        while active != 0 {
            let unit = active.trailing_zeros() as usize;
            hash = hash.rotate_left(11) ^ self.views[unit] ^ self.samplers[unit].rotate_left(23);
            active &= active - 1;
        }
        (hash.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> (64 - SLOTS.trailing_zeros())) as usize
    }
}

fn lookup<'a>(cache: &'a mut [Entry; SLOTS], key: &Material, recording: u64) -> &'a mut u64 {
    let entry = &mut cache[key.index()];
    if entry.recording != recording || entry.material != *key {
        // Eviction forgets the handle only. The pool owns every set until
        // the fence signals, so previously recorded draws remain valid.
        *entry = Entry {
            material: *key,
            recording,
            descriptor: 0,
        };
    }
    &mut entry.descriptor
}

/// The renderer owns the table and publishes a nonzero handle only after
/// an update succeeds. The returned slot is valid until the next lookup.
#[unsafe(no_mangle)]
pub extern "C" fn band_vk_material_slot(
    cache: &mut [Entry; SLOTS],
    key: &Material,
    recording: u64,
) -> *mut u64 {
    lookup(cache, key, recording)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn descriptor_lifetime_ends_at_each_submission_even_when_the_pool_returns() {
        assert_eq!(size_of::<Material>(), 280);
        assert_eq!(size_of::<Entry>(), 296);
        assert_eq!(std::mem::offset_of!(Entry, descriptor), 288);
        let mut table = [Entry::default(); SLOTS];
        let key = Material {
            active_mask: 1,
            buffer: 99,
            ..Material::default()
        };
        assert_eq!(*lookup(&mut table, &key, 0), 0);
        // A failed allocation must not create a hit.
        assert_eq!(*lookup(&mut table, &key, 0), 0);
        *lookup(&mut table, &key, 0) = 42;
        assert_eq!(*lookup(&mut table, &key, 0), 42);
        assert_eq!(*lookup(&mut table, &key, 2), 0);
    }

    #[test]
    fn collisions_and_recycled_texture_ids_never_return_stale_bindings() {
        let mut table = [Entry::default(); SLOTS];
        let mut key = Material {
            active_mask: 1 << 15,
            ..Material::default()
        };
        key.views[15] = 41;
        key.samplers[15] = 7;
        for change in 0..7 {
            let mut next = key;
            match change {
                0 => next.views[15] += 1,
                1 => next.samplers[15] += 1,
                2 => next.vertex_bytes += 16,
                3 => next.pixel_bytes += 16,
                4 => next.buffer += 1,
                5 => next.cube_mask = 1 << 15,
                _ => next.views[0] = 3,
            }
            if change >= 4 {
                assert_eq!(key.index(), next.index());
            }
            *lookup(&mut table, &key, 7) = 1024;
            assert_eq!(*lookup(&mut table, &next, 7), 0);
        }
    }
}
