//! Generic vertex PSOs have device lifetime. The program supplied to b0
//! belongs to an individual live slot, even when slots share the same PSO.
use super::{super::super::interpreter, Pipeline, PipelineState, Recipe, Session};
use std::{collections::HashMap, rc::Rc, time::Instant};

#[derive(Default)]
pub(super) struct Fallback {
    pipelines: HashMap<PipelineState, HashMap<String, Rc<Pipeline>>>,
    programs: HashMap<u32, Rc<interpreter::Program>>,
}

impl Fallback {
    pub fn warm(&mut self, session: &Session, mut progress: impl FnMut(usize, usize)) {
        let start = Instant::now();
        let mut candidates = HashMap::new();
        for recipe in session.prepared.pipelines.keys() {
            let Some(layout) = interpreter::layout(recipe.state) else {
                continue;
            };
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
        let total = ranked.len().min(interpreter::MAX_PIPELINES);
        for (index, ((state, pixel), _)) in ranked.into_iter().take(total).enumerate() {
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

    pub fn alias(&mut self, original: u32, slot: u32) {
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
    }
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
