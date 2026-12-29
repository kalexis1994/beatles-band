//! One bounded compiler per device. Only the renderer touches live PSO slots.
use super::{super::materials, Pipeline, PipelineState, Recipe, Release, Session};
mod fallback;
#[cfg(test)]
mod tests;
mod vertex_registers;
use crate::performance::Song;
use std::{
    collections::HashMap,
    ffi::{CString, c_char, c_void},
    ptr::{self, NonNull},
    rc::Rc,
    sync::{
        Arc,
        mpsc::{self, Receiver, SyncSender},
    },
    thread::{self, JoinHandle},
    time::Instant,
};

const MAX_IN_FLIGHT: usize = 16;
pub(crate) type Build =
    extern "C" fn(&PipelineState, *const c_char, *const c_char, bool) -> *mut c_void;
pub(crate) type Promote = extern "C" fn(u32, *mut c_void, *mut c_void);

struct Request {
    recipe: Arc<Recipe>,
    vertex: CString,
    pixel: CString,
}

impl Request {
    fn new(recipe: &Recipe) -> Option<Self> {
        let pixel = materials::pixel_source(recipe);
        Some(Self {
            recipe: Arc::new(recipe.clone()),
            vertex: CString::new(recipe.vertex.as_bytes()).ok()?,
            pixel: CString::new(pixel.as_bytes()).ok()?,
        })
    }

    fn build(&self, build: Build, release: Release, quick: bool) -> Option<Pipeline> {
        // Keep canonical sources for the persistent optimized build.
        let lowered = if quick {
            vertex_registers::lower(&self.recipe.vertex).and_then(|text| CString::new(text).ok())
        } else {
            None
        };
        let handle = build(
            &self.recipe.state,
            lowered.as_ref().unwrap_or(&self.vertex).as_ptr(),
            self.pixel.as_ptr(),
            quick,
        );
        Some(Pipeline {
            handle: NonNull::new(handle)?,
            release,
        })
    }
}

struct Pending {
    temporary: Rc<Pipeline>,
    slots: Vec<u32>,
    song: Option<Song>,
}

struct Completion {
    recipe: Arc<Recipe>,
    optimized: Option<Pipeline>,
    elapsed_ms: u128,
}

// SAFETY: The worker transfers exclusive ownership of one free-threaded
// D3D12 PSO reference. Its release callback is valid through worker join.
// Neither the device session nor a live slot crosses the thread boundary.
unsafe impl Send for Completion {}

pub(super) struct Compiler {
    probe: materials::Probe,
    build: Build,
    promote: Promote,
    pending: HashMap<Arc<Recipe>, Pending>,
    fallback: fallback::Fallback,
    requests: Option<SyncSender<Request>>,
    results: Receiver<Completion>,
    worker: Option<JoinHandle<()>>,
}

impl Compiler {
    fn start(
        probe: materials::Probe,
        build: Build,
        promote: Promote,
        release: Release,
    ) -> std::io::Result<Self> {
        let (requests, jobs) = mpsc::sync_channel::<Request>(MAX_IN_FLIGHT);
        // Pending includes completed jobs until the render thread consumes
        // them. A nonblocking result queue also allows shutdown to join first.
        let (completed, results) = mpsc::channel();
        let worker = thread::Builder::new()
            .name("pipeline-compiler".into())
            .spawn(move || {
                for request in jobs {
                    let start = Instant::now();
                    let optimized = request.build(build, release, false);
                    if completed
                        .send(Completion {
                            recipe: request.recipe,
                            optimized,
                            elapsed_ms: start.elapsed().as_millis(),
                        })
                        .is_err()
                    {
                        break;
                    }
                }
            })?;
        Ok(Self {
            probe,
            build,
            promote,
            pending: HashMap::new(),
            fallback: fallback::Fallback::default(),
            requests: Some(requests),
            results,
            worker: Some(worker),
        })
    }

    fn submit(
        &mut self,
        recipe: &Recipe,
        words: &[u32],
        slot: u32,
        song: Option<Song>,
        release: Release,
    ) -> Option<NonNull<c_void>> {
        if let Some(entry) = self.pending.get_mut(recipe) {
            self.fallback.alias(entry.slots[0], slot);
            entry.slots.push(slot);
            return Some(entry.temporary.handle);
        }
        if self.pending.len() >= MAX_IN_FLIGHT {
            return None;
        }
        let start = Instant::now();
        // A matching interpreter is already device-ready. Probing the disk
        // here can block the first draw even when no compilation is required.
        let request = Request::new(recipe)?;
        let (temporary, program, pixel_only) =
            if let Some((pipeline, program)) = self.fallback.pixel(recipe) {
                (pipeline, Some(program), true)
            } else if let Some((pipeline, program)) = self.fallback.resolve(recipe, words) {
                (pipeline, Some(program), false)
            } else {
                let vertex = &recipe.vertex;
                let status = (self.probe)(true, false, vertex.as_ptr(), vertex.len() as u32);
                if status & (materials::PRESENT | materials::DXIL) != 0 {
                    return None;
                }
                let quick = request.build(self.build, release, true)?;
                (Rc::new(quick), None, false)
            };
        let handle = temporary.handle;
        let identity = request.recipe.clone();
        self.requests.as_ref()?.try_send(request).ok()?;
        let interpreted = program.is_some();
        if let Some(program) = program {
            if pixel_only {
                self.fallback.install_pixel(slot, program);
            } else {
                self.fallback.install(slot, program);
            }
        }
        self.pending.insert(
            identity,
            Pending {
                temporary,
                slots: vec![slot],
                song,
            },
        );
        super::log_pipeline_event(format!(
            "[pipeline-live] queued slot={slot} interpreted={interpreted} pixel={pixel_only} first_draw_us={}",
            start.elapsed().as_micros()
        ));
        Some(handle)
    }

    pub(super) fn join(&mut self) {
        self.requests.take();
        if let Some(worker) = self.worker.take()
            && worker.join().is_err()
        {
            eprintln!("[pipeline-live] Compiler stopped unexpectedly");
        }
    }
}

impl Drop for Compiler {
    fn drop(&mut self) {
        self.join();
    }
}

impl Session {
    pub(super) fn publish_completed(&mut self) {
        while let Some(compiler) = &mut self.live {
            let Ok(result) = compiler.results.try_recv() else {
                break;
            };
            let Some(entry) = compiler.pending.remove(&result.recipe) else {
                continue;
            };
            let Some(pipeline) = result.optimized else {
                eprintln!("[pipeline-live] Optimization failed, retaining first-draw pipeline");
                continue;
            };
            for &slot in &entry.slots {
                (compiler.promote)(
                    slot,
                    entry.temporary.handle.as_ptr(),
                    pipeline.handle.as_ptr(),
                );
                compiler.fallback.retire(slot);
            }
            super::log_pipeline_event(format!(
                "[pipeline-live] promoted={} worker_ms={}",
                entry.slots.len(),
                result.elapsed_ms
            ));
            self.learn(entry.song, Arc::unwrap_or_clone(result.recipe), pipeline);
        }
    }
}

/// The callbacks and immutable device resources outlive this session.
/// Only the optimized build may run off the renderer thread.
pub(super) fn open_compiler(
    session: &mut Session,
    probe: materials::Probe,
    build: Build,
    promote: Promote,
    progress: impl FnMut(usize, usize),
) {
    if std::env::var_os("BAND_NO_ASYNC_PIPELINES").is_some() {
        return;
    }
    match Compiler::start(probe, build, promote, session.release) {
        Ok(mut compiler) => {
            compiler.fallback.warm(session, progress);
            session.live = Some(compiler);
        }
        Err(error) => eprintln!("[pipeline-live] Cannot start compiler: {error}"),
    }
}

/// Visit only device-lifetime interpreter pipelines before the first frame.
/// The callback may record commands but does not acquire the COM references.
#[unsafe(no_mangle)]
pub extern "C" fn band_prime_interpreters(
    session: Option<&Session>,
    bind: extern "C" fn(NonNull<c_void>),
) -> usize {
    let Some(compiler) = session.and_then(|session| session.live.as_ref()) else {
        return 0;
    };
    compiler
        .fallback
        .visit_prepared(|pipeline| bind(pipeline.handle))
}

/// A borrowed result must be retained by the caller for its append-only
/// slot. A null result requests the original synchronous build and fallback.
///
/// # Safety
/// The renderer lends an aligned array of `count` native instruction words
/// and two disjoint exclusive slot pointers. On success, the returned program may be
/// read until the slot is promoted after retirement or the session closes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn band_queue_live(
    session: &mut Session,
    slot: u32,
    code: *const u32,
    count: u32,
    program: &mut *const u32,
    pixel: &mut *const u32,
) -> *mut c_void {
    *program = ptr::null();
    *pixel = ptr::null();
    if !session.playing || count > 544 * 4 || code.is_null() || !code.is_aligned() {
        return ptr::null_mut();
    }
    // SAFETY: the renderer validated the guest program span before translation.
    let words = unsafe { std::slice::from_raw_parts(code, count as usize) };
    if let Some(compiler) = &mut session.live
        && let Some(recipe) = &session.pending
        && let Some(handle) =
            compiler.submit(recipe, words, slot, session.stream.song, session.release)
    {
        *program = compiler.fallback.words(slot);
        *pixel = compiler.fallback.pixel_words(slot);
        session.pending = None;
        return handle.as_ptr();
    }
    ptr::null_mut()
}
