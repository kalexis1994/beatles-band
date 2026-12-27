use super::*;
use std::{
    fs, io,
    sync::atomic::{AtomicUsize, Ordering},
};

static RELEASES: AtomicUsize = AtomicUsize::new(0);

extern "C" fn create(_: &PipelineState, _: *const c_char, _: *const c_char) -> *mut c_void {
    NonNull::<u8>::dangling().cast().as_ptr()
}

extern "C" fn release(_: NonNull<c_void>) {
    RELEASES.fetch_add(1, Ordering::Relaxed);
}

#[test]
fn only_successful_builds_cross_sessions_and_each_warm_handle_is_released_once() -> io::Result<()> {
    let directory = std::env::temp_dir().join(format!("band-warm-{}", std::process::id()));
    fs::create_dir(&directory)?;
    let state = PipelineState {
        words: [0; 32],
        attribute_mask: 7,
    };
    let find = |session: &mut Session, pixel: &CStr| {
        // SAFETY: the test owns this session and both strings are terminated.
        unsafe { band_find_pipeline(session, &state, c"vertex".as_ptr(), pixel.as_ptr()) }
    };
    let mut first = NonNull::new(open_session(&directory, create, release, |_, _| {})).unwrap();
    // SAFETY: each pointer is a distinct live allocation with one owner.
    unsafe {
        assert!(find(first.as_mut(), c"failed").is_null());
        assert!(find(first.as_mut(), c"valid").is_null());
        band_record_pipeline(first.as_mut());
        band_close_pipelines(first.as_ptr());
    }
    let mut next = NonNull::new(open_session(&directory, create, release, |_, _| {})).unwrap();
    // SAFETY: the second session owns the fake handle until shutdown.
    unsafe {
        assert!(find(next.as_mut(), c"failed").is_null());
        assert!(!find(next.as_mut(), c"valid").is_null());
        assert!(!find(next.as_mut(), c"valid").is_null());
        assert_eq!(RELEASES.load(Ordering::Relaxed), 0);
        band_close_pipelines(next.as_ptr());
    }
    assert_eq!(RELEASES.load(Ordering::Relaxed), 1);
    fs::remove_dir_all(directory)
}
