use super::super::tests::sample_key;
use super::*;
use std::{
    fs, io,
    sync::atomic::{AtomicUsize, Ordering},
};

static RELEASES: AtomicUsize = AtomicUsize::new(0);

extern "C" fn upload(_: &Key, _: *const u8, length: usize, padded: usize) -> *mut c_void {
    if length == 32 && padded == 512 {
        return NonNull::<u8>::dangling().cast().as_ptr();
    }
    ptr::null_mut()
}
extern "C" fn release(_: NonNull<c_void>) {
    RELEASES.fetch_add(1, Ordering::Relaxed);
}

#[test]
fn borrowed_hits_share_one_owned_resource_and_shutdown_joins_the_writer() -> io::Result<()> {
    let directory = std::env::temp_dir().join(format!("band-texture-{}", std::process::id()));
    fs::create_dir(&directory)?;
    let mut cold = NonNull::new(open_session(&directory, upload, release)).unwrap();
    let mut last = sample_key();
    // SAFETY: the session exclusively owns its handles. Each input remains
    // live for its synchronous call. Both sessions are returned exactly once.
    unsafe {
        for index in 0..MIN_BURST as u64 {
            let mut source = [0; 32];
            source[24..].copy_from_slice(&index.to_le_bytes());
            last.content_hash = band_texture_fingerprint(source.as_ptr(), 32);
            band_record_texture(cold.as_mut(), &last, source.as_ptr(), 32);
        }
        band_finish_texture_frame(cold.as_mut(), 1);
        band_close_textures(cold.as_ptr());
        let mut warm = NonNull::new(open_session(&directory, upload, release)).unwrap();
        let mut source = [0; 32];
        source[24..].copy_from_slice(&((MIN_BURST - 1) as u64).to_le_bytes());
        assert!(band_find_texture(warm.as_mut(), &last, ptr::null(), 32).is_null());
        assert!(band_find_texture(warm.as_mut(), &last, source.as_ptr(), 31).is_null());
        for _ in 0..2 {
            assert!(!band_find_texture(warm.as_mut(), &last, source.as_ptr(), 32).is_null());
        }
        source[0] = 1;
        assert!(band_find_texture(warm.as_mut(), &last, source.as_ptr(), 32).is_null());
        band_close_textures(warm.as_ptr());
    }
    assert_eq!(RELEASES.load(Ordering::Relaxed), MIN_BURST);
    fs::remove_dir_all(directory)
}

#[test]
fn live_fingerprint_includes_the_whole_unaligned_texture() {
    let mut bytes = [0u8; 1030];
    // SAFETY: the slice remains live for each call. Null input is rejected.
    unsafe {
        assert_eq!(band_texture_fingerprint(ptr::null(), 5), 0);
        let first = band_texture_fingerprint(bytes[1..].as_ptr(), 1029);
        assert_eq!(first, super::super::content_hash(&bytes[1..]));
        for offset in [1, 510, 1029] {
            bytes[offset] = 1;
            assert_ne!(band_texture_fingerprint(bytes[1..].as_ptr(), 1029), first);
            bytes[offset] = 0;
        }
    }
}
