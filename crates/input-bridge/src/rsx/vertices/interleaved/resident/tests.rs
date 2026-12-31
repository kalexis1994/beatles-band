use super::*;
use crate::rsx::vertices::interleaved::{POSITION, UV};

const MASK: u32 = POSITION | UV;

fn tail(offset: u32, bytes: u32) -> VertexRange {
    VertexRange {
        fingerprint: 0,
        offset,
        bytes,
    }
}

#[test]
fn only_identical_inputs_can_reuse_an_uploaded_range() {
    assert_eq!(size_of::<VertexRange>(), 16);
    let mut cache = ResidentMeshes {
        uploads: MeshCache::new(INPUT_BUDGET),
        arena: None,
    };
    let mut records = [[0; 36]; 2];
    let mut refs = [
        VertexRef { index: 0, base: 0 },
        VertexRef { index: 1, base: 0 },
    ];
    let mut output = [MaybeUninit::uninit(); 4];
    let mut first = tail(208, 64);
    assert!(cache.prepare::<MASK>(&records, 0, &refs, &mut output, &mut first));
    // SAFETY: a new range initializes all four float4 attributes.
    let bytes = unsafe { std::slice::from_raw_parts(output.as_ptr().cast::<u8>(), 64) };
    assert_eq!(first.fingerprint, xxhash_rust::xxh3::xxh3_64(bytes));
    assert_eq!(first.offset, 144);
    let mut hit = tail(144, 0);
    assert!(cache.prepare::<MASK>(&records, 0, &refs, &mut output, &mut hit));
    assert_eq!(hit, first);
    records[1][..4].copy_from_slice(&1.0f32.to_be_bytes());
    let mut changed = tail(144, 64);
    assert!(cache.prepare::<MASK>(&records, 0, &refs, &mut output, &mut changed));
    assert_eq!(changed.offset, 80);
    assert_ne!(changed.fingerprint, first.fingerprint);
    refs.swap(0, 1);
    let mut reordered = tail(80, 64);
    assert!(cache.prepare::<MASK>(&records, 0, &refs, &mut output, &mut reordered));
    assert_eq!(reordered.offset, 16);
    assert_ne!(reordered.fingerprint, changed.fingerprint);
    let mut retired_stream = tail(16, 16);
    assert!(cache.prepare::<MASK>(&records, 0, &refs, &mut output, &mut retired_stream));
    assert_eq!(retired_stream, reordered);
    band_rewind_meshes(Some(&mut cache));
    assert!(!cache.prepare::<MASK>(&records, 0, &refs, &mut output, &mut tail(208, 63)));
    assert!(!cache.prepare::<MASK>(&records, 0, &refs, &mut output, &mut tail(63, 64)));
    assert!(!cache.prepare::<MASK>(&records, 1, &refs, &mut output, &mut tail(208, 64)));
}
