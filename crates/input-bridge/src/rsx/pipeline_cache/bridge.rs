//! Renderer-thread ABI. Only owned source strings are sent to the disk worker.
use super::{PipelineState, Prepared, Recipe, loading_screen::LoadingScreen, storage};
use crate::{performance::Stage, rsx::song_preload::Stream};
use std::{
    ffi::{CStr, CString, c_char, c_void},
    path::Path,
    ptr::{self, NonNull},
    time::Instant,
};

type Create = extern "C" fn(&PipelineState, *const c_char, *const c_char) -> *mut c_void;
type Release = extern "C" fn(NonNull<c_void>);

struct Pipeline {
    handle: NonNull<c_void>,
    release: Release,
}

impl Drop for Pipeline {
    fn drop(&mut self) {
        (self.release)(self.handle);
    }
}

pub(in crate::rsx) struct Session {
    prepared: Prepared<Pipeline>,
    selected: Prepared<Pipeline>,
    stream: Stream<Recipe>,
    create: Create,
    release: Release,
    writer: storage::Writer,
    recorded: usize,
    hits: usize,
    pending: Option<Recipe>,
}

impl Session {
    fn learning_cache(&mut self) -> &mut Prepared<Pipeline> {
        if self.stream.song.is_some() {
            &mut self.selected
        } else {
            &mut self.prepared
        }
    }

    pub(in crate::rsx) fn advance(&mut self, stage: Stage) {
        if self.stream.select(stage, |path, sender| {
            if let Err(error) =
                storage::visit(path, |recipe| sender.send(recipe).is_ok(), |_, _| {})
            {
                eprintln!("[pipelines] Cannot read song recipes: {error}");
            }
        }) {
            self.selected = Prepared::new();
        }
        // Missing bytecode can make even one call to the compiler expensive.
        // Let the reader queue recipes while players choose a difficulty.
        if matches!(stage, Stage::Selected(_)) {
            return;
        }
        let done = self.stream.drain(|recipe| {
            if self.selected.can_fit(&recipe)
                && !self.prepared.pipelines.contains_key(&recipe)
                && !self.selected.pipelines.contains_key(&recipe)
                && let Some(handle) = prepare(&recipe, self.create, self.release)
            {
                self.selected.insert(recipe, handle);
            }
            true
        });
        if done && let Some(song) = self.stream.song {
            eprintln!(
                "[pipelines] song={} prepared={}",
                song.name(),
                self.selected.pipelines.len()
            );
        }
    }
}

fn prepare(recipe: &Recipe, create: Create, release: Release) -> Option<Pipeline> {
    let vertex = CString::new(recipe.vertex.as_bytes()).ok()?;
    let pixel = CString::new(recipe.pixel.as_bytes()).ok()?;
    let handle = NonNull::new(create(&recipe.state, vertex.as_ptr(), pixel.as_ptr()))?;
    Some(Pipeline { handle, release })
}

/// The callbacks stay valid until shutdown. Creation returns an owned COM
/// reference. The SDK takes a separate reference when a draw uses a hit.
/// The window callback only borrows BGRA pixels during the synchronous call.
#[unsafe(no_mangle)]
pub extern "C" fn band_prepare_pipelines(
    create: Create,
    release: Release,
    present: extern "C" fn(*const u8, u32, u32),
    language: u16,
    enabled: bool,
) -> *mut Session {
    let mut screen = LoadingScreen::new(language, present);
    // A persisted panel can be visible before the guest locale tables exist.
    // Recreating the device later must preserve native translations.
    {
        let mut input = crate::state();
        if input.labels.source.count == 0 {
            input.labels = screen.labels.clone();
        }
    }
    let session = if enabled && let Some(directory) = storage::directory() {
        open_session(&directory, create, release, |done, total| {
            screen.update(done, total)
        })
    } else {
        ptr::null_mut()
    };
    screen.finish();
    session
}

fn open_session(
    directory: &Path,
    create: Create,
    release: Release,
    progress: impl FnMut(usize, usize),
) -> *mut Session {
    let start = Instant::now();
    let mut prepared = Prepared::new();
    let mut failed = 0;
    let result = storage::visit(
        directory,
        |recipe| {
            if !prepared.can_fit(&recipe) || prepared.pipelines.contains_key(&recipe) {
                return true;
            }
            if let Some(pipeline) = prepare(&recipe, create, release) {
                prepared.insert(recipe, pipeline);
            } else {
                failed += 1;
            }
            true
        },
        progress,
    );
    let rejected = match result {
        Ok(count) => count,
        Err(error) => {
            eprintln!("[pipelines] Cannot load cache: {error}");
            return ptr::null_mut();
        }
    };
    let writer = match storage::start_writer(directory.to_path_buf()) {
        Ok(writer) => writer,
        Err(error) => {
            eprintln!("[pipelines] Cannot start cache writer: {error}");
            return ptr::null_mut();
        }
    };
    eprintln!(
        "[pipelines] ready={} rejected={rejected} failed={failed} startup_ms={}",
        prepared.pipelines.len(),
        start.elapsed().as_millis()
    );
    Box::into_raw(Box::new(Session {
        prepared,
        selected: Prepared::new(),
        stream: Stream::new(directory, "song-pipelines"),
        create,
        release,
        writer,
        recorded: 0,
        hits: 0,
        pending: None,
    }))
}

/// # Safety
/// The renderer lends its exclusive session and two terminated HLSL strings
/// for this call. A successful lookup returns a borrowed handle. After a
/// successful live build the caller can commit the miss for the disk worker.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn band_find_pipeline(
    session: &mut Session,
    state: &PipelineState,
    vertex: *const c_char,
    pixel: *const c_char,
) -> *mut c_void {
    session.pending = None;
    if vertex.is_null() || pixel.is_null() {
        return ptr::null_mut();
    }
    // SAFETY: both strings are the translator's live, terminated buffers.
    let (vertex, pixel) = unsafe { (CStr::from_ptr(vertex), CStr::from_ptr(pixel)) };
    let (Ok(vertex), Ok(pixel)) = (vertex.to_str(), pixel.to_str()) else {
        return ptr::null_mut();
    };
    let recipe = Recipe {
        state: *state,
        vertex: vertex.into(),
        pixel: pixel.into(),
    };
    let Some(pipeline) = session
        .selected
        .pipelines
        .get(&recipe)
        .or_else(|| session.prepared.pipelines.get(&recipe))
    else {
        if recipe.valid() && session.learning_cache().can_fit(&recipe) {
            session.pending = Some(recipe);
        }
        return ptr::null_mut();
    };
    session.hits += 1;
    if session.hits.is_power_of_two() {
        eprintln!("[pipelines] reused={}", session.hits);
    }
    pipeline.handle.as_ptr()
}

/// A failed D3D12 build leaves the pending entry uncommitted. The next
/// lookup replaces it, and rendering never waits for the disk worker.
#[unsafe(no_mangle)]
pub extern "C" fn band_record_pipeline(session: &mut Session) {
    if let Some(recipe) = session.pending.take() {
        let bytes = recipe.bytes();
        if session.writer.queue((session.stream.song, recipe)) {
            session.recorded += 1;
            let cache = session.learning_cache();
            cache.bytes += bytes;
            cache.queued += 1;
        } else {
            eprintln!("[pipelines] Writer unavailable or full, skipping cache entry");
        }
    }
}

/// # Safety
/// The renderer returns its session once, before releasing the D3D12 device.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn band_close_pipelines(session: *mut Session) {
    if !session.is_null() {
        // SAFETY: this is the matching allocation from band_prepare_pipelines.
        let session = unsafe { Box::from_raw(session) };
        eprintln!(
            "[pipelines] reused={} queued={}",
            session.hits, session.recorded
        );
    }
}

#[cfg(test)]
mod tests;
