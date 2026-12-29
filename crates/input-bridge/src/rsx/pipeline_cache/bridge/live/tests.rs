use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

fn recipe(mask: u32) -> Recipe {
    Recipe {
        vertex: "vertex".into(),
        pixel: "pixel".into(),
        state: PipelineState {
            words: [0; 32],
            attribute_mask: mask,
        },
    }
}

extern "C" fn cold(_: bool, _: bool, _: *const u8, _: u32) -> u32 {
    0
}
extern "C" fn cached(_: bool, _: bool, _: *const u8, _: u32) -> u32 {
    materials::PRESENT
}
extern "C" fn discard(_: NonNull<c_void>) {}
extern "C" fn unused(_: u32, _: *mut c_void, _: *mut c_void) {}

#[test]
fn unsupported_pairs_only_try_quick_builds_for_cold_legacy_vertices() -> std::io::Result<()> {
    extern "C" fn indexed(_: bool, _: bool, _: *const u8, _: u32) -> u32 {
        materials::DXIL
    }
    extern "C" fn build(
        _: &PipelineState,
        _: *const c_char,
        _: *const c_char,
        _: bool,
    ) -> *mut c_void {
        ptr::dangling_mut::<u8>().cast()
    }
    for probe in [cached as materials::Probe, indexed] {
        let mut compiler = Compiler::start(probe, build, unused, discard)?;
        assert!(compiler.submit(&recipe(1), &[], 0, None, discard).is_none());
    }
    let mut invalid = recipe(1);
    invalid.vertex.push('\0');
    assert!(Request::new(&invalid).is_none());
    Ok(())
}

#[test]
fn failed_first_draw_or_full_queue_returns_to_the_normal_path() -> std::io::Result<()> {
    extern "C" fn build(
        state: &PipelineState,
        _: *const c_char,
        _: *const c_char,
        quick: bool,
    ) -> *mut c_void {
        if quick && state.attribute_mask != 0 {
            ptr::dangling_mut::<u8>().cast()
        } else {
            ptr::null_mut()
        }
    }
    let mut compiler = Compiler::start(cold, build, unused, discard)?;
    assert!(compiler.submit(&recipe(0), &[], 0, None, discard).is_none());
    for mask in 1..=MAX_IN_FLIGHT as u32 {
        assert!(
            compiler
                .submit(&recipe(mask), &[], mask, None, discard)
                .is_some()
        );
    }
    assert!(
        compiler
            .submit(&recipe(99), &[], 99, None, discard)
            .is_none()
    );
    assert!(
        compiler
            .submit(&recipe(1), &[], 99, None, discard)
            .is_some()
    );
    compiler.join();
    let results: Vec<_> = compiler.results.try_iter().collect();
    assert_eq!(results.len(), MAX_IN_FLIGHT);
    assert!(results.iter().all(|result| result.optimized.is_none()));
    Ok(())
}

#[test]
fn shared_build_promotes_only_after_retirement_and_preserves_the_source_song() -> std::io::Result<()>
{
    use super::super::{band_close_pipelines, open_session};
    use crate::{performance::Stage, rsx::song_preload};
    static PROMOTED: AtomicUsize = AtomicUsize::new(0);
    static RELEASED: AtomicUsize = AtomicUsize::new(0);
    extern "C" fn release(_: NonNull<c_void>) {
        RELEASED.fetch_add(1, Ordering::Relaxed);
    }
    extern "C" fn build(
        _: &PipelineState,
        _: *const c_char,
        _: *const c_char,
        quick: bool,
    ) -> *mut c_void {
        if quick {
            ptr::dangling_mut::<u8>().cast()
        } else {
            ptr::dangling_mut::<u32>().cast()
        }
    }
    extern "C" fn promote(slot: u32, old: *mut c_void, new: *mut c_void) {
        if old != new && slot < 8 {
            PROMOTED.fetch_or(1 << slot, Ordering::Relaxed);
        }
    }
    extern "C" fn create(_: &PipelineState, _: *const c_char, _: *const c_char) -> *mut c_void {
        ptr::null_mut()
    }
    extern "C" fn compile(_: bool, _: bool, _: *const u8, _: u32, _: &mut u64) -> i32 {
        0
    }
    let root = std::env::temp_dir().join(format!("band-async-{}", std::process::id()));
    let mut session = NonNull::new(open_session(
        &root,
        create,
        release,
        Default::default(),
        materials::RecipeCompiler {
            probe: cached,
            compile,
        },
        |_, _| {},
    ))
    .unwrap();
    let mut name = [0; 64];
    name[0] = b'x';
    let song = Song::parse(name).unwrap();
    // SAFETY: this test exclusively owns the session through its matching close.
    unsafe {
        let cache = session.as_mut();
        cache.live = Some(Compiler::start(cold, build, promote, release)?);
        cache.pending = Some(recipe(7));
        let mut program = ptr::null();
        let mut pixel = ptr::null();
        let words = [0u32; 4];
        assert!(band_queue_live(cache, 1, words.as_ptr(), 4, &mut program, &mut pixel).is_null());
        cache.advance(Stage::Playing(song), false);
        for slot in [1, 2] {
            cache.pending = Some(recipe(7));
            assert!(
                !band_queue_live(cache, slot, words.as_ptr(), 4, &mut program, &mut pixel)
                    .is_null()
            );
            assert!(cache.pending.is_none());
        }
        cache.live.as_mut().unwrap().join();
        assert_eq!(PROMOTED.load(Ordering::Relaxed), 0);
        cache.stream.song = None;
        cache.advance(Stage::Idle, false);
        assert_eq!(PROMOTED.load(Ordering::Relaxed), 6);
        assert_eq!(cache.recorded, 1);
        assert_eq!(RELEASED.load(Ordering::Relaxed), 1);
        band_close_pipelines(session.as_ptr());
    }
    assert_eq!(RELEASED.load(Ordering::Relaxed), 2);
    assert_eq!(
        std::fs::read_dir(song_preload::directory(&root, song))?.count(),
        1
    );
    std::fs::remove_dir_all(root)
}
