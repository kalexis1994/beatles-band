//! One bounded compiler per device. Only the renderer touches live PSO slots.
use super::{super::materials, Pipeline, PipelineState, Recipe, Release, Session};
#[cfg(test)]
mod tests;
mod vertex_registers;
use crate::performance::Song;
use std::{
    collections::HashMap,
    ffi::{CString, c_char, c_void},
    ptr::{self, NonNull},
    sync::{
        Arc,
        mpsc::{self, Receiver, SyncSender},
    },
    thread::{self, JoinHandle},
    time::Instant,
};

const MAX_IN_FLIGHT: usize = 16;
type Build = extern "C" fn(&PipelineState, *const c_char, *const c_char, bool) -> *mut c_void;
type Promote = extern "C" fn(u32, *mut c_void, *mut c_void);

struct Request {
    recipe: Arc<Recipe>,
    vertex: CString,
    pixel: CString,
}

impl Request {
    fn cold(recipe: &Recipe, probe: materials::Probe) -> Option<Self> {
        let vertex = &recipe.vertex;
        let status = probe(true, false, vertex.as_ptr(), vertex.len() as u32);
        // DXC already compiles indexed programs quickly. A second version
        // makes the driver compile a second pipeline for the same draw.
        if status & (materials::PRESENT | materials::DXIL) != 0 {
            return None;
        }
        let pixel = materials::pixel_source(recipe);
        Some(Self {
            recipe: Arc::new(recipe.clone()),
            vertex: CString::new(vertex.as_bytes()).ok()?,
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
    temporary: Pipeline,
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
            requests: Some(requests),
            results,
            worker: Some(worker),
        })
    }

    fn submit(
        &mut self,
        recipe: &Recipe,
        slot: u32,
        song: Option<Song>,
        release: Release,
    ) -> Option<NonNull<c_void>> {
        if let Some(entry) = self.pending.get_mut(recipe) {
            entry.slots.push(slot);
            return Some(entry.temporary.handle);
        }
        if self.pending.len() >= MAX_IN_FLIGHT {
            return None;
        }
        let request = Request::cold(recipe, self.probe)?;
        let start = Instant::now();
        let temporary = request.build(self.build, release, true)?;
        let handle = temporary.handle;
        let identity = request.recipe.clone();
        self.requests.as_ref()?.try_send(request).ok()?;
        self.pending.insert(
            identity,
            Pending {
                temporary,
                slots: vec![slot],
                song,
            },
        );
        eprintln!(
            "[pipeline-live] queued slot={slot} first_draw_us={}",
            start.elapsed().as_micros()
        );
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
            }
            eprintln!(
                "[pipeline-live] promoted={} worker_ms={}",
                entry.slots.len(),
                result.elapsed_ms
            );
            self.learn(entry.song, Arc::unwrap_or_clone(result.recipe), pipeline);
        }
    }
}

/// The callbacks and immutable device resources outlive this session.
/// Only the optimized build may run off the renderer thread.
#[unsafe(no_mangle)]
pub extern "C" fn band_open_live_compiler(
    session: &mut Session,
    probe: materials::Probe,
    build: Build,
    promote: Promote,
) {
    if std::env::var_os("BAND_NO_ASYNC_PIPELINES").is_some() {
        return;
    }
    match Compiler::start(probe, build, promote, session.release) {
        Ok(compiler) => session.live = Some(compiler),
        Err(error) => eprintln!("[pipeline-live] Cannot start compiler: {error}"),
    }
}

/// A borrowed result must be retained by the caller for its append-only
/// slot. A null result requests the original synchronous build and fallback.
#[unsafe(no_mangle)]
pub extern "C" fn band_queue_live(session: &mut Session, slot: u32) -> *mut c_void {
    if session.playing
        && let Some(compiler) = &mut session.live
        && let Some(recipe) = &session.pending
        && let Some(handle) = compiler.submit(recipe, slot, session.stream.song, session.release)
    {
        session.pending = None;
        return handle.as_ptr();
    }
    ptr::null_mut()
}
