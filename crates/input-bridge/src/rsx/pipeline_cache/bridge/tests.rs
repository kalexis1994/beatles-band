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
fn song_changes_keep_shared_handles_without_recreating_them() -> io::Result<()> {
    use crate::{performance::Song, rsx::song_preload};
    static BUILDS: AtomicUsize = AtomicUsize::new(0);
    extern "C" fn build(_: &PipelineState, _: *const c_char, _: *const c_char) -> *mut c_void {
        BUILDS.fetch_add(1, Ordering::Relaxed);
        NonNull::<u8>::dangling().cast().as_ptr()
    }
    extern "C" fn discard(_: NonNull<c_void>) {}
    let directory = std::env::temp_dir().join(format!("band-resident-{}", std::process::id()));
    let recipe = Recipe {
        vertex: "vertex".into(),
        pixel: "pixel".into(),
        state: PipelineState {
            words: [0; 32],
            attribute_mask: 3,
        },
    };
    let songs = (*b"ab").map(|letter| {
        let mut id = [0; 64];
        id[0] = letter;
        Song::parse(id).unwrap()
    });
    for song in songs {
        let folder = song_preload::directory(&directory, song);
        fs::create_dir_all(&folder)?;
        storage::save(&folder, &recipe)?;
    }
    let mut session = NonNull::new(open_session(
        &directory,
        build,
        discard,
        Default::default(),
        |_, _| {},
    ))
    .unwrap();
    // SAFETY: the fake session owns the handle. Only this test accesses it.
    unsafe {
        let cache = session.as_mut();
        assert_eq!(cache.prepared.pipelines.len(), 1);
        assert_eq!(band_live_pipeline_slot(cache, 7), u32::MAX);
        band_index_live_pipeline(cache, 7, 0);
        band_index_live_pipeline(cache, (1 << 32) | 7, 1);
        for song in songs {
            cache.advance(Stage::Selected(song), false);
            cache.advance(Stage::Loading(song), false);
            cache.imports = ImportWarmup::Preparing(vec![recipe.clone()].into_iter());
            cache.advance(Stage::Playing(song), true);
            assert!(matches!(cache.imports, ImportWarmup::Preparing(_)));
            assert_eq!(cache.stream.song, Some(song));
            assert_eq!(band_live_pipeline_slot(cache, 7), 0);
            assert_eq!(band_live_pipeline_slot(cache, (1 << 32) | 7), 1);
            assert!(
                !band_find_pipeline(cache, &recipe.state, c"vertex".as_ptr(), c"pixel".as_ptr())
                    .is_null()
            );
            cache.advance(Stage::Idle, true);
            assert!(matches!(cache.imports, ImportWarmup::Inactive));
        }
        assert_eq!(BUILDS.load(Ordering::Relaxed), 1);
        band_close_pipelines(session.as_ptr());
    }
    fs::remove_dir_all(directory)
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
    let mut first = NonNull::new(open_session(
        &directory,
        create,
        release,
        Default::default(),
        |_, _| {},
    ))
    .unwrap();
    // SAFETY: each pointer is a distinct live allocation with one owner.
    unsafe {
        assert!(find(first.as_mut(), c"failed").is_null());
        assert!(find(first.as_mut(), c"valid").is_null());
        band_record_pipeline(first.as_mut(), NonNull::<u8>::dangling().cast());
        band_index_live_pipeline(first.as_mut(), u64::MAX, 3);
        assert!(!find(first.as_mut(), c"valid").is_null());
        band_close_pipelines(first.as_ptr());
    }
    let mut next = NonNull::new(open_session(
        &directory,
        create,
        release,
        Default::default(),
        |_, _| {},
    ))
    .unwrap();
    // SAFETY: the second session owns the fake handle until shutdown.
    unsafe {
        assert_eq!(band_live_pipeline_slot(next.as_ref(), u64::MAX), u32::MAX);
        assert!(find(next.as_mut(), c"failed").is_null());
        assert!(!find(next.as_mut(), c"valid").is_null());
        assert!(!find(next.as_mut(), c"valid").is_null());
        assert_eq!(RELEASES.load(Ordering::Relaxed), 1);
        band_close_pipelines(next.as_ptr());
    }
    assert_eq!(RELEASES.load(Ordering::Relaxed), 2);
    fs::remove_dir_all(directory)
}

#[test]
fn loading_old_recipes_collapses_only_inactive_draw_state() -> io::Result<()> {
    let directory = std::env::temp_dir().join(format!("band-inactive-{}", std::process::id()));
    fs::create_dir_all(&directory)?;
    let mut recipe = Recipe {
        state: PipelineState {
            words: [0; 32],
            attribute_mask: 7,
        },
        vertex: "vertex".into(),
        pixel: "pixel".into(),
    };
    let writer = storage::start_writer(directory.clone())?;
    for (enabled, source) in [(0, 1), (0, 2), (1, 1), (1, 2)] {
        recipe.state.words[4] = enabled;
        recipe.state.words[5] = source;
        assert!(writer.queue((None, recipe.clone())));
    }
    drop(writer);
    extern "C" fn discard(_: NonNull<c_void>) {}
    let session = open_session(&directory, create, discard, Default::default(), |_, _| {});
    assert!(!session.is_null());
    // SAFETY: the test owns this live session and returns it exactly once.
    unsafe {
        assert_eq!((*session).prepared.pipelines.len(), 3);
        band_close_pipelines(session);
    }
    fs::remove_dir_all(directory)
}
