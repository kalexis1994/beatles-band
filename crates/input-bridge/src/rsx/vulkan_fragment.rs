//! Cache only program-derived facts. Texture state, prompt selection and
//! inline constants are still evaluated for each draw.
use xxhash_rust::xxh3::xxh3_64;

const SLOTS: usize = 64;
const MAX_BYTES: usize = 4096;

#[derive(Default)]
#[repr(C)]
pub struct Analysis {
    seed: u64,
    structural_hash: u64,
    sampled: u32,
    gamma: u32,
    expand: u32,
    valid: u32,
}

#[repr(C)]
pub struct Entry {
    analysis: Analysis,
    length: u32,
    bytes: [u8; MAX_BYTES],
}

fn select<'a>(entry: &'a mut Entry, program: &[u8]) -> &'a mut Analysis {
    if entry.length as usize != program.len() || entry.bytes[..program.len()] != *program {
        entry.bytes[..program.len()].copy_from_slice(program);
        entry.length = program.len() as u32;
        entry.analysis = Analysis::default();
    }
    &mut entry.analysis
}

/// # Safety
/// The engine lends its exclusive zero-initialized cache and a separate
/// readable program span. The returned entry is borrowed until the next
/// lookup. A null result asks the caller to use its stack-local analysis.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn band_vk_fragment_slot(
    cache: &mut [Entry; SLOTS],
    source: *const u8,
    length: u32,
) -> *mut Analysis {
    if source.is_null()
        || !(16..=MAX_BYTES).contains(&(length as usize))
        || !length.is_multiple_of(16)
    {
        return std::ptr::null_mut();
    }
    // SAFETY: eng_guest_programs validates the complete span before lookup.
    let program = unsafe { std::slice::from_raw_parts(source, length as usize) };
    let slot = xxh3_64(program) as usize % SLOTS;
    select(&mut cache[slot], program)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_address_and_same_slot_require_identical_programs() {
        assert_eq!(size_of::<Analysis>(), 32);
        assert_eq!(size_of::<Entry>(), 4136);
        let mut entry = Entry {
            bytes: [0; MAX_BYTES],
            length: 0,
            analysis: Analysis::default(),
        };
        let mut code = [0; MAX_BYTES];
        select(&mut entry, &code).structural_hash = 17;
        assert_eq!(select(&mut entry, &code).structural_hash, 17);
        code[MAX_BYTES - 1] = 1;
        assert_eq!(select(&mut entry, &code).structural_hash, 0);
        select(&mut entry, &code).valid = 1;
        assert_eq!(select(&mut entry, &code[..16]).valid, 0);
    }
}
