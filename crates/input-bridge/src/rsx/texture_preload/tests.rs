use super::*;

pub(super) fn sample_key() -> Key {
    Key {
        format: 0x86,
        width: 8,
        height: 8,
        mip_count: 1,
        content_hash: 0,
    }
}

#[test]
fn validates_block_extents_mip_tails_and_upload_padding() {
    assert_eq!(size_of::<Key>(), 24);
    let mut key = sample_key();
    key.mip_count = 4;
    assert_eq!(
        key.layout(),
        Some(Layout {
            source_bytes: 56,
            upload_bytes: 2048
        })
    );
    key.format = 0x88;
    assert_eq!(key.layout().unwrap().source_bytes, 112);
    for invalid in [
        Key {
            format: 0xa6,
            ..key
        },
        Key { width: 0, ..key },
        Key {
            height: 8192,
            ..key
        },
        Key { width: 1023, ..key },
        Key {
            mip_count: 0,
            ..key
        },
        Key {
            mip_count: 5,
            ..key
        },
    ] {
        assert!(invalid.layout().is_none());
    }
}

#[test]
fn hash_collisions_and_failed_uploads_cannot_substitute_a_texture() {
    let mut prepared = Prepared::new();
    let key = sample_key();
    prepared.insert(key, vec![1; 32], |_, _, _| None);
    assert_eq!(prepared.upload_bytes, 0);
    prepared.insert(key, vec![1; 31], |_, _, _| Some(2));
    prepared.insert(key, vec![1; 32], |_, _, _| Some(3));
    prepared.insert(key, vec![1; 32], |_, _, _| Some(4));
    assert_eq!(prepared.find(&key, &[1; 32]), Some(&3));
    assert_eq!(prepared.find(&key, &[2; 32]), None);
    assert_eq!(
        prepared.find(
            &Key {
                width: 16,
                height: 4,
                ..key
            },
            &[1; 32]
        ),
        None
    );
    assert_eq!(prepared.upload_bytes, 512);
    prepared.upload_bytes = MAX_UPLOAD_BYTES - 511;
    prepared.insert(
        Key {
            content_hash: 2,
            ..key
        },
        vec![1; 32],
        |_, _, _| Some(5),
    );
    assert_eq!(prepared.images.len(), 1);
}

#[test]
fn capture_is_deduplicated_and_bounded() {
    let mut batch = Batch::default();
    for hash in 0..=MAX_ENTRIES {
        let key = Key {
            content_hash: hash as u64,
            ..sample_key()
        };
        batch.record(key, &[0; 32]);
        batch.record(key, &[1; 32]);
    }
    assert_eq!(batch.images.len(), MAX_ENTRIES);
    assert_eq!(batch.bytes, 32 * MAX_ENTRIES);
    assert_eq!(batch.images[&sample_key()], vec![0; 32]);
}
