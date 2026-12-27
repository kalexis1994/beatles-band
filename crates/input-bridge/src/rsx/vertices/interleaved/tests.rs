use super::*;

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
