use super::*;

#[test]
fn same_address_checks_bytes_base_and_restart_before_reuse() {
    let mut source = [65535u16, 12, 3, 12, 12, 65535].map(u16::to_be_bytes);
    let mut vertices = [MaybeUninit::uninit(); 6];
    let mut indices = [MaybeUninit::uninit(); 6];
    for (base, replacement) in [(0, 3), (0, 3), (0, 12), (41, 2)] {
        source[2] = u16::to_be_bytes(replacement);
        let used = prepare(&source, base, u32::MAX, &mut vertices, &mut indices).unwrap();
        assert_eq!(used, if replacement == 12 { 2 } else { 3 });
        // SAFETY: success initialized every index and the first used references.
        let refs = unsafe { vertices[..used as usize].assume_init_ref() };
        let compact = unsafe { indices.assume_init_ref() };
        assert_eq!(compact[0], 0);
        assert_eq!(compact[1], 1);
        for (i, bytes) in compact.iter().zip(source) {
            assert_eq!(
                refs[*i as usize],
                VertexRef {
                    index: u16::from_be_bytes(bytes) as u32,
                    base
                }
            );
        }
    }
    indices.fill(MaybeUninit::new(77));
    assert!(prepare(&source, 41, 12, &mut vertices, &mut indices).is_none());
    // SAFETY: the sentinel above initialized all indices.
    assert_eq!(unsafe { indices.assume_init_ref() }, &[77; 6]);
}

#[test]
fn invalid_abi_ranges_request_the_original_decoder() {
    for count in [0, 95, 96, 65537, u32::MAX] {
        // SAFETY: the adapter rejects null buffers before reading.
        assert_eq!(
            unsafe {
                band_prepare_indices(
                    std::ptr::null(),
                    count,
                    0,
                    0,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                )
            },
            0
        );
    }
}
