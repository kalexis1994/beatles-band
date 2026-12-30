//! Predict draws by disc material identity. Only an exact match of both
//! generated stages and the full render state can claim a prepared handle.
#[cfg(any(feature = "song-benchmark", test))]
mod capture;
mod index;
#[cfg(test)]
mod tests;

use super::{Catalog, MAX_BYTES, MAX_RECIPES, MAX_SHADER, Parameters, Recipe, TOPOLOGIES};
use crate::rsx::disc_materials::{
    Translate, disc,
    package::{self, Material, Program},
    translate_program,
};
use serde::Deserialize;
use std::{collections::HashMap, io, path::Path, time::Instant};

const PLAN: &str = include_str!("material_plan.json");

#[derive(Deserialize)]
struct Plan {
    states: Vec<Parameters>,
    draws: Vec<Draw>,
}

// Family and variation refer to the S3SP directory. Cube maps change the
// sampler declaration. The last two indices select render state and topology.
#[derive(Deserialize, serde::Serialize, PartialEq, Eq, PartialOrd, Ord)]
struct Draw(String, String, u32, usize, u32);

impl Plan {
    fn parse(text: &str) -> io::Result<Self> {
        let plan: Self = serde_json::from_str(text)?;
        if plan.draws.is_empty()
            || plan.draws.len() > MAX_RECIPES
            || plan
                .draws
                .iter()
                .any(|Draw(_, variation, cube, state, topology)| {
                    variation.len() != 16
                        || u64::from_str_radix(variation, 16).is_err()
                        || !matches!(cube, 0 | 16)
                        || *state >= plan.states.len()
                        || *topology >= TOPOLOGIES
                })
        {
            return Err(io::Error::other("Invalid Vulkan material plan"));
        }
        Ok(plan)
    }

    fn resolve<'a>(
        &self,
        materials: impl Iterator<Item = Material<'a>>,
        translate: Translate,
    ) -> Vec<(Recipe, u32)> {
        let mut directory = HashMap::new();
        for m in materials {
            let pair = (m.vertex, m.pixel);
            // Skip conflicting entries instead of relying on archive order.
            let slot = directory
                .entry((m.family, m.variation))
                .or_insert(Some(pair));
            if *slot != Some(pair) {
                *slot = None;
            }
        }
        let mut sources = Sources::new(translate);
        let mut remaining = MAX_BYTES;
        let mut resolved = Vec::new();
        for Draw(family, variation, cube, state, topology) in &self.draws {
            let Ok(id) = u64::from_str_radix(variation, 16) else {
                continue;
            };
            let Some(Some(&(vertex, pixel))) =
                directory.get(&(family.as_str(), id)).map(Option::as_ref)
            else {
                continue;
            };
            let parameters = self.states[*state];
            let alpha = if parameters.alpha[0] != 0 {
                parameters.alpha[1]
            } else {
                0
            };
            let Some(vertex) = sources.get(vertex, 0, 0) else {
                continue;
            };
            let Some(fragment) = sources.get(pixel, *cube, alpha) else {
                continue;
            };
            let recipe = Recipe {
                parameters,
                vertex,
                fragment,
            };
            if !recipe.valid() {
                continue;
            }
            let Some(left) = remaining.checked_sub(recipe.vertex.len() + recipe.fragment.len())
            else {
                break;
            };
            remaining = left;
            resolved.push((recipe, *topology));
        }
        resolved
    }
}

struct Sources<'a> {
    translate: Translate,
    buffer: Vec<u8>,
    cache: HashMap<(Program<'a>, u32, u32), Option<String>>,
}
impl<'a> Sources<'a> {
    fn new(translate: Translate) -> Self {
        Self {
            translate,
            buffer: vec![0; MAX_SHADER],
            cache: HashMap::new(),
        }
    }
    fn get(&mut self, program: Program<'a>, cube: u32, alpha: u32) -> Option<String> {
        self.cache
            .entry((program, cube, alpha))
            .or_insert_with(|| {
                let (text, _) =
                    translate_program(program, self.translate, &mut self.buffer, cube, alpha)?;
                std::str::from_utf8(text).ok().map(str::to_owned)
            })
            .clone()
    }
}

pub(super) fn prepare(
    catalog: &mut Catalog,
    disc_root: &Path,
    cache: &Path,
    translate: Translate,
) -> io::Result<()> {
    let started = Instant::now();
    let root = disc_root.join("PS3_GAME/USRDIR/gen");
    let parts = disc::parts(&root)?;
    if parts.is_empty() {
        return Err(io::Error::other("No ARK parts found"));
    }
    let plan = Plan::parse(PLAN)?;
    #[cfg(any(feature = "song-benchmark", test))]
    if let Some(path) = std::env::var_os("BAND_VK_PLAN_OUTPUT")
        && let Err(error) = capture::export(Path::new(&path), catalog, &root, &parts, translate)
    {
        eprintln!("[vk-materials] Cannot export observations: {error}");
    }
    let index = index::Index::new(cache, &parts, PLAN);
    let saved = index.as_ref().and_then(index::Index::load);
    let cached = saved.is_some();
    let recipes = if let Some(recipes) = saved {
        recipes
    } else {
        let archives = disc::scan(&root, &parts, |_| {})?;
        let materials = archives
            .iter()
            .filter_map(|bytes| package::parse(bytes))
            .flatten();
        let recipes = plan.resolve(materials, translate);
        if recipes.is_empty() {
            return Err(io::Error::other("No matching disc materials"));
        }
        if let Some(index) = index
            && let Err(error) = index.save(&recipes)
        {
            eprintln!("[vk-materials] Cannot save startup index: {error}");
        }
        recipes
    };
    let count = recipes.len();
    let before = catalog.recipes.len();
    for (recipe, topology) in recipes {
        catalog.restore(recipe, topology);
    }
    eprintln!(
        "[vk-materials] resolved={count}/{} added={} cached={cached} elapsed_ms={}",
        plan.draws.len(),
        catalog.recipes.len() - before,
        started.elapsed().as_millis()
    );
    Ok(())
}
