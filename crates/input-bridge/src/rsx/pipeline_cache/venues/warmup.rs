//! An empty startup library can gain its first venue while the game is running.
//! Retain the compact index until the native content scan has completed.
use super::{Prepared, Recipe, StageMaterials, Usage};
use std::time::{Duration, Instant};

#[derive(Default)]
pub(in crate::rsx::pipeline_cache) enum ImportWarmup {
    #[default]
    Inactive,
    Waiting(StageMaterials),
    Preparing(std::vec::IntoIter<Recipe>),
}

impl ImportWarmup {
    /// Run on the renderer thread, outside gameplay. A single driver call
    /// cannot be preempted. Check the cache again before every creation.
    pub(in crate::rsx::pipeline_cache) fn advance<P>(
        &mut self,
        has_imports: bool,
        cache: &mut Prepared<P>,
        mut prepare: impl FnMut(&Recipe) -> Option<P>,
    ) {
        if !has_imports {
            return;
        }
        if let Self::Waiting(materials) = self {
            // Composites were already allocated at boot. Leave at least
            // half the remaining slots and source bytes for live discoveries.
            let recipes = materials.within_budget(cache, Usage::ImportOnly, 2);
            eprintln!("[pipelines] Live import candidates={}", recipes.len());
            *self = Self::Preparing(recipes.into_iter());
            return;
        }
        let Self::Preparing(queue) = self else { return };
        let start = Instant::now();
        for recipe in queue.by_ref().take(16) {
            if cache.can_fit(&recipe)
                && !cache.pipelines.contains_key(&recipe)
                && let Some(pipeline) = prepare(&recipe)
            {
                cache.insert(recipe, pipeline);
            }
            if start.elapsed() >= Duration::from_millis(2) {
                break;
            }
        }
        if queue.len() == 0 {
            *self = Self::Inactive;
            eprintln!("[pipelines] Live import warmup finished");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_import_queues_once_and_preserves_intervening_live_draws() {
        let mut materials = StageMaterials::default();
        materials.observe(
            "standard",
            0x0060_0000,
            b"float4 a0:ATTR0; float4 a2:ATTR2; float4 a3:ATTR3; float4 a8:ATTR8;",
            b"rsx_tex[7].Sample(rsx_samp[7], uv); rsx_tex[10].Sample(rsx_samp[10], uv);",
        );
        let mut cache = Prepared::new();
        let mut recipe = materials
            .candidates(&cache, Usage::ImportOnly)
            .pop()
            .unwrap();
        let mut warmup = ImportWarmup::Waiting(materials);
        warmup.advance(false, &mut cache, |_| unreachable!());
        warmup.advance(true, &mut cache, |_| unreachable!());
        assert!(matches!(warmup, ImportWarmup::Preparing(_)));
        cache.insert(recipe.clone(), 8);
        warmup.advance(true, &mut cache, |_| unreachable!());
        assert_eq!(cache.pipelines[&recipe], 8);
        assert!(matches!(warmup, ImportWarmup::Inactive));
        recipe.state.words[0] ^= 1;
        warmup = ImportWarmup::Preparing(vec![recipe.clone(); 18].into_iter());
        warmup.advance(true, &mut cache, |_| Some(9));
        assert_eq!(cache.pipelines[&recipe], 9);
        assert!(matches!(warmup, ImportWarmup::Preparing(_)));
        for _ in 0..18 {
            warmup.advance(true, &mut cache, |_| unreachable!());
        }
        assert!(matches!(warmup, ImportWarmup::Inactive));
    }
}
