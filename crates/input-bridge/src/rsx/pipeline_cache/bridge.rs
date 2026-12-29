//! Renderer-thread ABI. Only owned source strings are sent to the disk worker.
mod live;
use super::venues::{ImportWarmup, Usage};
use super::{PipelineState, Prepared, Recipe, loading_screen::LoadingScreen, storage};
use crate::{performance::Stage, rsx::song_preload::Stream};
use std::{
    ffi::{CStr, CString, c_char, c_void},
    path::Path,
    ptr::{self, NonNull},
    time::Instant,
};

// Keep each timing record in one write. Redirected stderr is unbuffered
// and the native renderer can emit events between formatted arguments.
fn log_pipeline_event(mut line: String) {
    use std::io::Write;
    line.push('\n');
    let _ = std::io::stderr().write_all(line.as_bytes());
}

type Create = extern "C" fn(&PipelineState, *const c_char, *const c_char) -> *mut c_void;
type Release = extern "C" fn(NonNull<c_void>);

/// The renderer supplies an exclusive copy of its 32 scalar state words.
#[unsafe(no_mangle)]
pub extern "C" fn band_normalize_render_state(words: &mut [u32; 32]) {
    super::render_state::normalize(words);
}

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
    // The device's live PSO array is append-only and outlives this session.
    // Recipe eviction and song changes never retire live slots.
    live_slots: std::collections::HashMap<u64, u32>,
    prepared: Prepared<Pipeline>,
    selected: Prepared<Pipeline>,
    stream: Stream<Recipe>,
    imports: ImportWarmup,
    overflow: bool,
    create: Create,
    release: Release,
    writer: storage::Writer,
    recorded: usize,
    hits: usize,
    pending: Option<Recipe>,
    live: Option<live::Compiler>,
    playing: bool,
    trace: bool,
}

impl Session {
    fn learning_cache(&mut self) -> &mut Prepared<Pipeline> {
        if self.overflow && self.stream.song.is_some() {
            &mut self.selected
        } else {
            &mut self.prepared
        }
    }

    pub(in crate::rsx) fn advance(&mut self, stage: Stage, has_imports: bool) {
        self.playing = matches!(stage, Stage::Playing(_));
        self.publish_completed();
        if !matches!(stage, Stage::Playing(_)) {
            self.imports
                .advance(has_imports, &mut self.prepared, |recipe| {
                    prepare(recipe, self.create, self.release)
                });
        }
        if self.trace
            && self.stream.song != stage.song()
            && let Some(song) = stage.song()
        {
            log_pipeline_event(format!("[pipeline-trace] song={}", song.name()));
        }
        if !self.overflow {
            self.stream.song = stage.song();
            return;
        }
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
/// Translation and model probes run on this thread, compilation on joined workers.
/// Neither callback retains a borrowed pointer after returning.
#[unsafe(no_mangle)]
pub extern "C" fn band_prepare_pipelines(
    create: Create,
    release: Release,
    present: extern "C" fn(*const u8, u32, u32),
    language: u16,
    enabled: bool,
    preparing_new: extern "C" fn() -> bool,
    version: u32,
    translate: super::materials::Translate,
    compile: super::materials::Compile,
    probe: super::materials::Probe,
    build: Option<live::Build>,
    promote: live::Promote,
) -> *mut Session {
    let (resolution, motion_supported) = {
        let input = crate::state();
        let display = &input.display;
        (
            display.pending.unwrap_or(display.current).resolution,
            display.reconstruction_support != 0,
        )
    };
    let mut screen = LoadingScreen::new(language, resolution, present);
    // A persisted panel can be visible before the guest locale tables exist.
    // Recreating the device later must preserve native translations.
    {
        let mut input = crate::state();
        if input.labels.source.count == 0 {
            input.labels = screen.labels.clone();
        }
    }
    let session = if enabled && let Some(directory) = storage::directory() {
        let (scanned, effects) = super::materials::prepare(
            &directory,
            version,
            translate,
            compile,
            motion_supported,
            |percent| screen.update(percent, 100),
        );
        let compiler = super::materials::RecipeCompiler { probe, compile };
        let mut compiling = false;
        let session = open_session(
            &directory,
            create,
            release,
            effects,
            compiler,
            |percent, stage_work| {
                compiling |= stage_work;
                let percent = if build.is_some() {
                    percent * 3 / 4
                } else {
                    percent
                };
                if scanned {
                    screen.update(90 + percent / 10, 100);
                } else if compiling || preparing_new() {
                    screen.update(percent, 100);
                }
            },
        );
        // SAFETY: open_session returns either null or a fresh allocation.
        // No foreign code can access it before this function returns.
        if let Some(build) = build
            && let Some(cache) = unsafe { session.as_mut() }
        {
            live::open_compiler(cache, probe, build, promote, |done, total| {
                if scanned || compiling || preparing_new() {
                    let percent = 75 + done * 25 / total;
                    screen.update(if scanned { 90 + percent / 10 } else { percent }, 100);
                }
            });
        }
        session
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
    effects: super::composites::SceneEffects,
    compiler: super::materials::RecipeCompiler,
    mut progress: impl FnMut(usize, bool),
) -> *mut Session {
    let start = Instant::now();
    let mut prepared = Prepared::new();
    let mut failed = 0;
    let result = super::catalog::plan(directory, |done, total| {
        progress(done * 10 / total.max(1), false);
    });
    let (report, recipes) = match result {
        Ok(plan) => plan,
        Err(error) => {
            eprintln!("[pipelines] Cannot load cache: {error}");
            return ptr::null_mut();
        }
    };
    compiler.precompile(&recipes, |done, total| {
        progress(10 + done * 20 / total, true)
    });
    let count = recipes.len();
    for (index, recipe) in recipes.into_iter().enumerate() {
        if let Some(pipeline) = prepare(&recipe, create, release) {
            prepared.insert(recipe, pipeline);
        } else {
            failed += 1;
        }
        progress(30 + (index + 1) * 20 / count, false);
    }
    let mut imports = ImportWarmup::Inactive;
    if !report.overflow {
        let (has_imports, output) = {
            let input = crate::state();
            let has_imports = input
                .quickplay_songs
                .values()
                .any(|status| *status == song_library::quickplay::Availability::Published);
            // Canvas selection precedes pipeline preparation. The swap chain
            // acknowledges the pending output only after the startup screen.
            let output = input
                .display
                .pending
                .as_ref()
                .unwrap_or(&input.display.current);
            (has_imports, *output)
        };
        let mut effects = effects;
        effects.venues = effects.venues.for_output(output.reconstruction, output.hdr);
        let mut candidates = effects.venues.candidates(&prepared, Usage::Disc);
        let disc = candidates.len();
        if has_imports {
            candidates.extend(effects.venues.candidates(&prepared, Usage::ImportOnly));
        }
        let imported = candidates.len() - disc;
        effects.append_candidates(&prepared, &mut candidates, output.hdr);
        if !has_imports {
            imports = ImportWarmup::Waiting(effects.venues);
        }
        let total = candidates.len();
        let initial = prepared.pipelines.len();
        for (index, recipe) in candidates.into_iter().enumerate() {
            progress(50 + index * 50 / total, false);
            if !prepared.can_fit(&recipe) {
                break;
            }
            if let Some(handle) = prepare(&recipe, create, release) {
                prepared.insert(recipe, handle);
            } else {
                failed += 1;
            }
        }
        eprintln!(
            "[pipelines] scene_candidates={total} disc_candidates={disc} imported_candidates={imported} prepared={}",
            prepared.pipelines.len() - initial
        );
    }
    let writer = match storage::start_writer(directory.to_path_buf()) {
        Ok(writer) => writer,
        Err(error) => {
            eprintln!("[pipelines] Cannot start cache writer: {error}");
            return ptr::null_mut();
        }
    };
    eprintln!(
        "[pipelines] ready={} songs={} rejected={} failed={failed} overflow={} startup_ms={}",
        prepared.pipelines.len(),
        report.songs,
        report.rejected,
        report.overflow,
        start.elapsed().as_millis()
    );
    Box::into_raw(Box::new(Session {
        live_slots: std::collections::HashMap::new(),
        prepared,
        imports,
        selected: Prepared::new(),
        overflow: report.overflow,
        stream: Stream::new(directory, "song-pipelines"),
        create,
        release,
        writer,
        recorded: 0,
        hits: 0,
        pending: None,
        live: None,
        playing: false,
        trace: std::env::var_os("BAND_PIPELINE_TRACE").is_some(),
    }))
}

/// The caller validates the slot against the live array before binding it.
#[unsafe(no_mangle)]
pub extern "C" fn band_live_pipeline_slot(session: &Session, key: u64) -> u32 {
    session.live_slots.get(&key).copied().unwrap_or(u32::MAX)
}

/// Called only after the renderer has successfully appended the pipeline.
#[unsafe(no_mangle)]
pub extern "C" fn band_index_live_pipeline(session: &mut Session, key: u64, slot: u32) {
    session.live_slots.insert(key, slot);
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
        if session.trace {
            let song = session.stream.song;
            let pair_known = session
                .prepared
                .pipelines
                .keys()
                .chain(session.selected.pipelines.keys())
                .any(|known| known.vertex == recipe.vertex && known.pixel == recipe.pixel);
            let w = &state.words;
            let file = storage::trace_file_name(&recipe);
            log_pipeline_event(format!(
                "[pipeline-trace] miss song={} known_pair={pair_known} layout={:04x} alpha={} blend={} depth={}/{} cull={} target={}/{} stencil={} units={:04x} packed_depth={} recipe={}",
                song.as_ref().map_or("none", |song| song.name()),
                state.attribute_mask,
                w[0],
                w[4],
                w[11],
                w[12],
                w[14],
                w[18],
                w[19],
                w[20],
                super::venues::sampled_units(pixel),
                pixel.contains("band_sample_depth("),
                file.as_deref().unwrap_or("unavailable")
            ));
        }
        if recipe.valid() && session.learning_cache().can_fit(&recipe) {
            session.pending = Some(recipe);
        }
        return ptr::null_mut();
    };
    session.hits += 1;
    if session.hits.is_power_of_two() {
        log_pipeline_event(format!("[pipelines] reused={}", session.hits));
    }
    pipeline.handle.as_ptr()
}

/// A failed D3D12 build leaves the pending entry uncommitted. The next
/// lookup replaces it, and rendering never waits for the disk worker.
#[unsafe(no_mangle)]
pub extern "C" fn band_record_pipeline(session: &mut Session, handle: NonNull<c_void>) {
    // The caller transfers an extra reference even when the cache is full.
    let pipeline = Pipeline {
        handle,
        release: session.release,
    };
    if let Some(recipe) = session.pending.take() {
        session.learn(session.stream.song, recipe, pipeline);
    }
}

impl Session {
    fn learn(
        &mut self,
        song: Option<crate::performance::Song>,
        recipe: Recipe,
        pipeline: Pipeline,
    ) {
        if self.writer.queue((song, recipe.clone())) {
            self.recorded += 1;
        } else {
            eprintln!("[pipelines] Writer unavailable or full, skipping cache entry");
        }
        // A background build may finish after switching songs or filling the cache.
        if self.overflow && song != self.stream.song {
            return;
        }
        let cache = self.learning_cache();
        if cache.can_fit(&recipe) && !cache.pipelines.contains_key(&recipe) {
            cache.insert(recipe, pipeline);
        }
    }
}

/// # Safety
/// The renderer returns its session once, before releasing the D3D12 device.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn band_close_pipelines(session: *mut Session) {
    if !session.is_null() {
        // SAFETY: this is the matching allocation from band_prepare_pipelines.
        let mut session = unsafe { Box::from_raw(session) };
        if let Some(compiler) = &mut session.live {
            compiler.join();
        }
        session.publish_completed();
        eprintln!(
            "[pipelines] reused={} queued={}",
            session.hits, session.recorded
        );
    }
}

#[cfg(test)]
mod tests;
