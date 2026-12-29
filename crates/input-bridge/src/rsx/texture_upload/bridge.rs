use super::{Extent, MAX_MIPS, Source, Texel};

/// The caller lends disjoint source and unused mapped upload ranges for
/// this call. Return zero without touching the upload if staging is unsafe
/// or unsupported. Padding stays uninitialized and is never sampled.
///
/// # Safety
/// The source must be readable for the supplied length. The destination
/// must be writable for the supplied capacity, starting at a 512-byte
/// placement boundary. The extent array belongs exclusively to the caller.
#[unsafe(no_mangle)]
unsafe extern "C" fn band_stage_texture(
    source: &Source,
    bytes: *const u8,
    length: usize,
    upload: *mut Texel,
    capacity: usize,
    extents: &mut [Extent; MAX_MIPS],
) -> u32 {
    if bytes.is_null() || upload.is_null() || length > isize::MAX as usize {
        return 0;
    }
    let Some(chain) = source.plan(length, capacity) else {
        return 0;
    };
    // SAFETY: the plan bounds both disjoint slices to the caller's buffers.
    // Mapped write-combined memory is only written, never read.
    let (bytes, destination) = unsafe {
        (
            std::slice::from_raw_parts(bytes, length),
            std::slice::from_raw_parts_mut(upload, chain.upload_bytes / 4),
        )
    };
    chain.stage(source, bytes, destination, extents);
    chain.count as u32
}

#[test]
fn incomplete_chains_never_publish_or_write_a_partial_upload() {
    let source = Source {
        format: 0x85,
        width: 4,
        height: 4,
        mip_count: 2,
        pitch: 0,
        remap: 0xaae4,
    };
    let mut extents = [Extent::default(); MAX_MIPS];
    let input = [33u8; 80];
    let mut output = [0xccu8; 1536];
    for (bytes, capacity) in [(79, 1536), (80, 1535)] {
        // SAFETY: the supplied lengths are within both independent arrays.
        let written = unsafe {
            band_stage_texture(
                &source,
                input.as_ptr(),
                bytes,
                output.as_mut_ptr().cast(),
                capacity,
                &mut extents,
            )
        };
        assert_eq!(written, 0);
        assert!(output.iter().all(|&value| value == 0xcc));
    }
    // SAFETY: both buffers are live and disjoint for the duration of the call.
    let written = unsafe {
        band_stage_texture(
            &source,
            input.as_ptr(),
            input.len(),
            output.as_mut_ptr().cast(),
            output.len(),
            &mut extents,
        )
    };
    assert_eq!(written, 2);
    assert_eq!(extents[1].offset_bytes, 1024);
    assert_eq!(&output[1024..1032], &[33; 8]);
    assert_eq!(output[1032], 0xcc);
    assert_eq!(std::mem::size_of::<Source>(), 24);
    assert_eq!(std::mem::size_of::<Extent>(), 12);
}

#[cfg(test)]
pub(super) fn stage_for_test(source: &Source, input: &[u8], output: &mut [[u8; 4]]) {
    let mut extents = [Extent::default(); MAX_MIPS];
    // SAFETY: both slices are disjoint and initialized. The decoder writes
    // complete byte arrays, leaving the initialized padding untouched.
    let written = unsafe {
        band_stage_texture(
            source,
            input.as_ptr(),
            input.len(),
            output.as_mut_ptr().cast(),
            std::mem::size_of_val(output),
            &mut extents,
        )
    };
    assert!(written > 0);
}
