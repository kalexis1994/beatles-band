//! Generic PSOs have device lifetime. Each program supplied to b0 or b1
//! belongs to an individual live slot, even when slots share the same PSO.
use super::{
    super::super::{interpreter, pixel_interpreter},
    Pipeline, PipelineState, Recipe, Session,
};
use std::{collections::HashMap, rc::Rc, time::Instant};

type Pipelines = HashMap<PipelineState, HashMap<String, Rc<Pipeline>>>;
const PIXEL_LIMIT: usize = 48;

#[derive(Default)]
pub(super) struct Fallback {
    pipelines: Pipelines,
    pixels: Pipelines,
    programs: HashMap<u32, Rc<interpreter::Program>>,
    pixel_programs: HashMap<u32, Rc<interpreter::Program>>,
}

impl Fallback {
    pub(super) fn visit_prepared(&self, mut visit: impl FnMut(&Pipeline)) -> usize {
        let mut count = 0;
        for group in self.pipelines.values().chain(self.pixels.values()) {
            for pipeline in group.values() {
                visit(pipeline);
                count += 1;
            }
        }
        count
    }

    pub fn warm(&mut self, session: &Session, mut progress: impl FnMut(usize, usize)) {
        let start = Instant::now();
        let mut candidates = HashMap::new();
        let mut vertices = HashMap::new();
        let pixel_enabled = std::env::var_os("BAND_NO_PIXEL_INTERPRETER").is_none();
        let vertex_enabled = std::env::var_os("BAND_NO_VERTEX_INTERPRETER").is_none();
        for recipe in session.prepared.pipelines.keys() {
            let Some(layout) = interpreter::layout(recipe.state) else {
                continue;
            };
            if pixel_enabled && recipe.state.words[0] == 0 {
                *vertices
                    .entry((recipe.state, recipe.vertex.as_str()))
                    .or_insert(0usize) += 1;
            }
            if !vertex_enabled {
                continue;
            }
            *candidates
                .entry((layout, recipe.pixel.as_str()))
                .or_insert(0usize) += 2;
            // Skinned meshes can also occur without the weight and index
            // streams. A candidate still requires an exact live layout match.
            if recipe.state.attribute_mask & 0x82 == 0x82 {
                let mut rigid = recipe.state;
                rigid.attribute_mask &= !0x82;
                if let Some(layout) = interpreter::layout(rigid) {
                    *candidates
                        .entry((layout, recipe.pixel.as_str()))
                        .or_default() += 1;
                }
            }
        }
        let mut ranked: Vec<_> = candidates.into_iter().collect();
        ranked.sort_unstable_by_key(|((state, pixel), priority)| {
            (
                std::cmp::Reverse(*priority),
                state.attribute_mask,
                state.words,
                *pixel,
            )
        });
        let mut ready = 0;
        let mut shaders = HashMap::new();
        let limit = ranked.len().min(interpreter::MAX_PIPELINES);
        let total = limit + vertices.len().min(PIXEL_LIMIT);
        for (index, ((state, pixel), _)) in ranked.into_iter().take(limit).enumerate() {
            progress(index, total);
            let count = state.attribute_mask.count_ones();
            let vertex = shaders
                .entry(count)
                .or_insert_with(|| interpreter::shader(count));
            let recipe = Recipe {
                state,
                vertex: vertex.clone(),
                pixel: pixel.to_owned(),
            };
            if let Some(pipeline) = super::super::prepare(&recipe, session.create, session.release)
            {
                self.pipelines
                    .entry(state)
                    .or_default()
                    .insert(recipe.pixel, Rc::new(pipeline));
                ready += 1;
            }
        }
        eprintln!(
            "[vertex-interpreter] shaders={} ready={ready} startup_ms={}",
            shaders.len(),
            start.elapsed().as_millis()
        );
        let start = Instant::now();
        let mut vertices: Vec<_> = vertices.into_iter().collect();
        vertices.sort_unstable_by_key(|((state, vertex), priority)| {
            (
                std::cmp::Reverse(*priority),
                state.attribute_mask,
                state.words,
                *vertex,
            )
        });
        let mut ready = 0;
        for (index, ((state, vertex), _)) in vertices.into_iter().take(PIXEL_LIMIT).enumerate() {
            progress(limit + index, total);
            let recipe = Recipe {
                state,
                vertex: vertex.into(),
                pixel: pixel_interpreter::SHADER.into(),
            };
            if let Some(pipeline) = super::super::prepare(&recipe, session.create, session.release)
            {
                self.pixels
                    .entry(state)
                    .or_default()
                    .insert(recipe.vertex, Rc::new(pipeline));
                ready += 1;
            }
        }
        eprintln!(
            "[pixel-interpreter] ready={ready} startup_ms={}",
            start.elapsed().as_millis()
        );
    }

    pub fn pixel(&self, recipe: &Recipe) -> Option<(Rc<Pipeline>, interpreter::Program)> {
        let pipeline = self.pixels.get(&recipe.state)?.get(&recipe.vertex)?;
        let program = pixel_interpreter::decode(&recipe.pixel)?;
        Some((pipeline.clone(), program))
    }

    pub fn resolve(
        &self,
        recipe: &Recipe,
        words: &[u32],
    ) -> Option<(Rc<Pipeline>, interpreter::Program)> {
        let layout = interpreter::layout(recipe.state)?;
        let pipeline = self.pipelines.get(&layout)?.get(&recipe.pixel)?;
        let program = interpreter::decode(words, recipe.state.attribute_mask)?;
        Some((pipeline.clone(), program))
    }

    pub fn install(&mut self, slot: u32, program: interpreter::Program) {
        self.programs.insert(slot, Rc::new(program));
    }

    pub fn install_pixel(&mut self, slot: u32, program: interpreter::Program) {
        self.pixel_programs.insert(slot, Rc::new(program));
    }

    pub fn pixel_words(&self, slot: u32) -> *const u32 {
        self.pixel_programs
            .get(&slot)
            .map_or(std::ptr::null(), |program| program.as_ptr().cast())
    }

    pub fn alias(&mut self, original: u32, slot: u32) {
        if let Some(program) = self.pixel_programs.get(&original) {
            self.pixel_programs.insert(slot, program.clone());
        }
        if let Some(program) = self.programs.get(&original) {
            self.programs.insert(slot, program.clone());
        }
    }

    pub fn words(&self, slot: u32) -> *const u32 {
        self.programs
            .get(&slot)
            .map_or(std::ptr::null(), |program| program.as_ptr().cast())
    }

    pub fn retire(&mut self, slot: u32) {
        self.programs.remove(&slot);
        self.pixel_programs.remove(&slot);
    }
}

#[test]
fn startup_borrows_both_interpreter_sets_without_installing_live_slots() {
    use std::{ffi::c_void, ptr::NonNull};
    extern "C" fn discard(_: NonNull<c_void>) {}
    let mut fallback = Fallback::default();
    assert_eq!(fallback.visit_prepared(|_| unreachable!()), 0);
    let state = PipelineState {
        words: [0; 32],
        attribute_mask: 5,
    };
    let vertex = Rc::new(Pipeline {
        handle: NonNull::<u8>::dangling().cast(),
        release: discard,
    });
    let pixel = Rc::new(Pipeline {
        handle: NonNull::<u32>::dangling().cast(),
        release: discard,
    });
    fallback
        .pipelines
        .entry(state)
        .or_default()
        .insert("pixel".into(), vertex.clone());
    fallback
        .pixels
        .entry(state)
        .or_default()
        .insert("vertex".into(), pixel.clone());
    let mut visited = Vec::new();
    assert_eq!(
        fallback.visit_prepared(|pipeline| visited.push(pipeline.handle)),
        2
    );
    assert_eq!(visited, [vertex.handle, pixel.handle]);
    assert_eq!(
        (Rc::strong_count(&vertex), Rc::strong_count(&pixel)),
        (2, 2)
    );
    assert!(fallback.programs.is_empty() && fallback.pixel_programs.is_empty());
}

#[test]
fn accepted_programs_share_storage_only_until_the_last_alias_retires() {
    use std::{ffi::c_void, ptr::NonNull};
    extern "C" fn discard(_: NonNull<c_void>) {}
    let mut fallback = Fallback::default();
    let mut recipe = Recipe {
        state: PipelineState {
            words: [0; 32],
            attribute_mask: 0x105,
        },
        vertex: "cold".into(),
        pixel: "known".into(),
    };
    recipe.state.words[11] = 1;
    recipe.state.words[12] = 1;
    recipe.state.words[19] = 1;
    let pipeline = Pipeline {
        handle: NonNull::<u8>::dangling().cast(),
        release: discard,
    };
    fallback
        .pipelines
        .entry(interpreter::layout(recipe.state).unwrap())
        .or_default()
        .insert(recipe.pixel.clone(), Rc::new(pipeline));
    let words = [1 << 30 | 63 << 15, 1 << 22, 2 << 23, 15 << 13 | 1];
    let (_, program) = fallback.resolve(&recipe, &words).unwrap();
    fallback.install(2, program);
    fallback.alias(2, 5);
    let view = fallback.words(2);
    assert!(!view.is_null());
    fallback.retire(2);
    assert_eq!(view, fallback.words(5));
    fallback.retire(5);
    assert!(fallback.words(5).is_null());
    assert!(fallback.resolve(&recipe, &words[..3]).is_none());
    recipe.state.words[13] = 513;
    assert!(fallback.resolve(&recipe, &words).is_none());
    recipe.state.words[13] = 0;
    recipe.pixel.push_str(" changed");
    assert!(fallback.resolve(&recipe, &words).is_none());
}

#[test]
fn pixel_aliases_never_bind_as_vertex_operations() {
    let mut fallback = Fallback::default();
    let program = vec![[1, 1, 0, 0], [0xf001, 0xe420, 0, 0]].into_boxed_slice();
    let address = program.as_ptr().cast();
    fallback.install_pixel(3, program);
    fallback.alias(3, 4);
    fallback.retire(3);
    assert!(fallback.words(4).is_null());
    assert!(fallback.pixel_words(3).is_null());
    assert_eq!(fallback.pixel_words(4), address);
    fallback.retire(4);
    assert!(fallback.pixel_words(4).is_null());
}

#[test]
fn prepared_interpreter_skips_all_render_thread_file_probes() -> std::io::Result<()> {
    use std::{
        ffi::{c_char, c_void},
        ptr::{self, NonNull},
        sync::atomic::{AtomicUsize, Ordering},
    };
    static PROBES: AtomicUsize = AtomicUsize::new(0);
    extern "C" fn probe(_: bool, _: bool, _: *const u8, _: u32) -> u32 {
        PROBES.fetch_add(1, Ordering::Relaxed);
        0
    }
    extern "C" fn fail(
        _: &PipelineState,
        _: *const c_char,
        _: *const c_char,
        _: bool,
    ) -> *mut c_void {
        ptr::null_mut()
    }
    extern "C" fn discard(_: NonNull<c_void>) {}
    extern "C" fn unused(_: u32, _: *mut c_void, _: *mut c_void) {}
    let mut compiler = super::Compiler::start(probe, fail, unused, discard)?;
    let mut state = PipelineState {
        words: [0; 32],
        attribute_mask: 5,
    };
    state.words[11] = 1;
    state.words[12] = 1;
    state.words[19] = 1;
    let recipe = Recipe {
        state,
        vertex: "new".into(),
        pixel: "known".into(),
    };
    let pipeline = Rc::new(Pipeline {
        handle: NonNull::<u8>::dangling().cast(),
        release: discard,
    });
    compiler
        .fallback
        .pipelines
        .entry(interpreter::layout(state).unwrap())
        .or_default()
        .insert(recipe.pixel.clone(), pipeline.clone());
    let words = [1 << 30 | 63 << 15, 1 << 22, 2 << 23, 15 << 13 | 1];
    assert_eq!(
        compiler.submit(&recipe, &words, 0, None, discard),
        Some(pipeline.handle)
    );
    assert_eq!(PROBES.load(Ordering::Relaxed), 0);
    compiler.join();
    assert!(!compiler.fallback.words(0).is_null());
    Ok(())
}
