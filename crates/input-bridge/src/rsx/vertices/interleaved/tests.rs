use super::*;

#[test]
fn remapped_stage_triangles_retain_vertex_order_without_resident_buffers() {
    let mut fields = [Field::default(); 16];
    fields[0] = Field {
        offset: 0,
        format: 2,
        components: 3,
    };
    fields[8] = Field {
        offset: 12,
        format: 3,
        components: 2,
    };
    let mut records = [[0; 36]; 32];
    for (index, record) in records.iter_mut().enumerate() {
        record[..4].copy_from_slice(&(index as f32).to_be_bytes());
        record[12..14].copy_from_slice(&0x3c00u16.to_be_bytes());
    }
    let corners: [u32; 96] = std::array::from_fn(|i| (i * 7 % 32) as u32);
    let mut refs = corners.map(|index| VertexRef { index, base: 25 });
    let mut indices = [MaybeUninit::uninit(); 96];
    let count = super::super::compact(&mut refs, &mut indices);
    assert_eq!(count, Some(32));
    let mut output = [MaybeUninit::uninit(); 64];
    // SAFETY: the first 32 compact references map to the complete source
    // span at base 25. Each writes two attributes in the separate output.
    assert!(unsafe {
        band_unpack_vertices(
            &fields,
            POSITION | UV,
            25,
            records.as_ptr(),
            32,
            refs.as_ptr(),
            32,
            output.as_mut_ptr(),
            None,
            None,
        )
    });
    // SAFETY: both calls succeeded and covered their full output arrays.
    let (indices, output) = unsafe { (indices.assume_init_ref(), output.assume_init_ref()) };
    for (corner, index) in corners.into_iter().zip(indices) {
        let slot = *index as usize * 2;
        assert_eq!(output[slot], [corner as f32, 0., 0., 1.]);
        assert_eq!(output[slot + 1], [1., 0., 0., 1.]);
    }
}

#[test]
fn changing_any_record_or_the_reference_order_refreshes_the_mesh() {
    let mut source = [[0; 36]; 128];
    let mut refs: [VertexRef; 128] = std::array::from_fn(|index| VertexRef {
        index: index as u32,
        base: 0,
    });
    let mut output = [MaybeUninit::uninit(); 256];
    for (x, swap) in [(1.0_f32, false), (1.0, false), (2.0, false), (2.0, true)] {
        source[43][..4].copy_from_slice(&x.to_be_bytes());
        if swap {
            refs.swap(43, 81);
        }
        assert!(snapshots::unpack_cached::<{ POSITION | UV }>(
            &source,
            0,
            &refs,
            &mut output
        ));
        // SAFETY: a successful decode initialized all positions and UVs.
        let positions = unsafe { output.assume_init_ref() };
        assert_eq!(positions[if swap { 162 } else { 86 }][0], x);
    }
    assert!(!snapshots::unpack_cached::<{ POSITION | UV }>(
        &source,
        1,
        &refs,
        &mut output
    ));
}

#[test]
fn signed_vectors_half_specials_and_padding_match_the_sdk() {
    assert_eq!(size_of::<Field>(), 12);
    assert_eq!(half(0x8001).to_bits(), 0x8000_0000);
    assert_eq!(half(0x7c00), f32::INFINITY);
    assert_eq!(half(0xbc00), -1.0);
    assert_eq!(half(0x7c01).to_bits(), 0x7f80_2000);
    assert_eq!(
        vector(0x7ff | (1023 << 11) | (512 << 22)),
        [-1.0 / 1023.0, 1.0, -512.0 / 511.0, 1.0]
    );
}

#[test]
fn enclosing_span_and_format_are_required_even_for_wrapped_indices() {
    let mut fields = [Field::default(); 16];
    fields[0] = Field {
        offset: 0,
        format: 2,
        components: 3,
    };
    fields[8] = Field {
        offset: 12,
        format: 3,
        components: 2,
    };
    let mut source = [[0; 36]; 2];
    source[0][..4].copy_from_slice(&2f32.to_be_bytes());
    let mut output = [MaybeUninit::uninit(); 2];
    let reference = VertexRef {
        index: 1,
        base: 0xfffff,
    };
    let mut decode = |fields: &[Field; 16], first, reference: &VertexRef| {
        // SAFETY: one reference, two mapped records and two output attributes.
        unsafe {
            band_unpack_vertices(
                fields,
                POSITION | UV,
                first,
                source.as_ptr(),
                2,
                reference,
                1,
                output.as_mut_ptr(),
                None,
                None,
            )
        }
    };
    assert!(!decode(&fields, 1, &reference));
    fields[8].format = 4;
    assert!(!decode(&fields, 0, &reference));
    fields[8].format = 3;
    assert!(decode(&fields, 0, &reference));
    // SAFETY: a successful decode initialized both slots.
    let decoded = output.map(|attr| unsafe { attr.assume_init() });
    assert_eq!(decoded, [[2.0, 0.0, 0.0, 1.0], [0.0, 0.0, 0.0, 1.0]]);
}
