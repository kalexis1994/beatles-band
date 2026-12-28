//! Full-span mutation detection shared by both graphics backends.
use xxhash_rust::xxh3::xxh3_64;

/// # Safety
/// The live renderer lends the full readable span for the duration of
/// the call. The span can include row padding, mip levels and partial words.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn band_texture_fingerprint(source: *const u8, bytes: u32) -> u64 {
    if source.is_null() || bytes == 0 || bytes as usize > isize::MAX as usize {
        return 0;
    }
    // SAFETY: the adapter validated the entire mapping before this call.
    xxh3_64(unsafe { std::slice::from_raw_parts(source, bytes as usize) })
}

#[test]
fn live_fingerprint_includes_the_whole_unaligned_texture() {
    let mut bytes = [0u8; 1030];
    // SAFETY: the slice remains live for each call. Null input is rejected.
    unsafe {
        assert_eq!(band_texture_fingerprint(std::ptr::null(), 5), 0);
        let first = band_texture_fingerprint(bytes[1..].as_ptr(), 1029);
        assert_eq!(first, xxh3_64(&bytes[1..]));
        for offset in [1, 510, 1029] {
            bytes[offset] = 1;
            assert_ne!(band_texture_fingerprint(bytes[1..].as_ptr(), 1029), first);
            bytes[offset] = 0;
        }
    }
}
