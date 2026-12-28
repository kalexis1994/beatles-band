use super::super::tests::sample_key;
use super::*;

#[test]
fn legacy_blocks_keep_their_disk_checksum_and_gain_a_live_key() -> io::Result<()> {
    let source = [0; 32];
    let mut bytes = b"BTX1".to_vec();
    let key = sample_key();
    for word in [1, key.format, key.width, key.height, key.mip_count] {
        bytes.extend_from_slice(&word.to_le_bytes());
    }
    let checksum = 1469598103934665603_u64.wrapping_mul(1099511628211_u64.wrapping_pow(4));
    bytes.extend_from_slice(&checksum.to_le_bytes());
    bytes.extend_from_slice(&source);
    let batch = read_batch(&bytes[..])?;
    assert_eq!(
        batch.images.keys().next().unwrap().content_hash,
        content_hash(&source)
    );
    let mut saved = Vec::new();
    write_batch(&mut saved, &batch)?;
    assert_eq!(saved, bytes);
    Ok(())
}

#[test]
fn small_changes_accumulate_only_in_their_own_song() -> io::Result<()> {
    let root = std::env::temp_dir().join(format!("band-materials-{}", std::process::id()));
    fs::create_dir(&root)?;
    let writer = start_writer(root.clone())?;
    let mut id = [0; 64];
    id[0] = b'a';
    let first = Song::parse(id).unwrap();
    id[0] = b'b';
    let other = Song::parse(id).unwrap();
    for byte in [5, 6] {
        let source = [byte; 32];
        let key = Key {
            content_hash: content_hash(&source),
            ..sample_key()
        };
        let mut batch = Batch::default();
        batch.record(key, &source);
        assert!(writer.queue((Some(first), batch)));
    }
    drop(writer);
    visit(&root, |_, _| {
        panic!("song material entered the startup cache")
    });
    assert!(song_batch(&song_preload::directory(&root, other)).is_none());
    let path = song_preload::directory(&root, first);
    assert_eq!(song_batch(&path).unwrap().images.len(), 2);
    fs::write(path.join("materials.bin"), b"truncated")?;
    assert!(song_batch(&path).is_none());
    fs::remove_dir_all(root)
}

#[test]
fn truncated_corrupt_and_oversized_batches_are_rejected_before_upload() -> io::Result<()> {
    let mut batch = Batch::default();
    let source = [7; 32];
    let key = Key {
        content_hash: content_hash(&source),
        ..sample_key()
    };
    batch.record(key, &source);
    let mut bytes = vec![];
    write_batch(&mut bytes, &batch)?;
    let restored = read_batch(&bytes[..])?;
    assert_eq!(restored.images[&key], source);
    for end in 0..bytes.len() {
        assert!(read_batch(&bytes[..end]).is_err());
    }
    for index in [0, 7, 8, 16, 23, 24, 32, 63] {
        let mut changed = bytes.clone();
        changed[index] ^= 0xff;
        assert!(read_batch(&changed[..]).is_err());
    }
    Ok(())
}

#[test]
fn rotating_storage_never_grows_past_three_batches() -> io::Result<()> {
    let directory = std::env::temp_dir().join(format!("band-rotation-{}", std::process::id()));
    fs::create_dir(&directory)?;
    for byte in 0..5 {
        let source = [byte; 32];
        let mut batch = Batch::default();
        batch.record(
            Key {
                content_hash: content_hash(&source),
                ..sample_key()
            },
            &source,
        );
        save(&directory, &batch)?;
    }
    let mut found = vec![];
    visit(&directory, |_, source| found.push(source[0]));
    assert_eq!(found.len(), 3);
    assert!(found.contains(&4));
    fs::remove_dir_all(directory)
}
