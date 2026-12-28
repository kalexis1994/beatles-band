//! The PPU produces scene commands asynchronously. Totals indicate the
//! cadence of guest work, not which image owns a given command.
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Default)]
pub(crate) struct ScenePasses([AtomicU64; 4]);

impl ScenePasses {
    fn record(&self, counter: u32, mask: u32) {
        if counter != super::SCENE_COUNTER {
            return;
        }
        let index = match mask {
            7 => 0,
            1 => 1,
            2 => 2,
            _ => 3,
        };
        self.0[index].fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn totals(&self) -> [u64; 4] {
        self.0.each_ref().map(|count| count.load(Ordering::Relaxed))
    }
}

#[cfg(target_os = "linux")]
pub(crate) use bridge::{PASSES, publish_gameplay};

#[cfg(target_os = "linux")]
#[allow(unsafe_code)]
mod bridge {
    use super::{Ordering, ScenePasses};
    use crate::render_pacing::SCENE_COUNTER;
    use std::sync::{LazyLock, atomic::AtomicBool};

    pub(crate) static PASSES: LazyLock<ScenePasses> = LazyLock::new(ScenePasses::default);
    static GAMEPLAY: AtomicBool = AtomicBool::new(false);
    static COMBINE: LazyLock<bool> =
        LazyLock::new(|| std::env::var_os("BAND_VK_SPLIT_SCENE").as_deref() != Some("1".as_ref()));

    // Publish only the validated screen state. Contention on the input lock
    // must not intermittently restore a split scene on the render thread.
    pub(crate) fn publish_gameplay(active: bool) {
        GAMEPLAY.store(active, Ordering::Relaxed);
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn band_begin_scene(counter: u32) {
        if counter == SCENE_COUNTER {
            crate::animation::set_timed_play(*COMBINE && GAMEPLAY.load(Ordering::Relaxed));
        }
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn band_end_scene(counter: u32, mask: u32) {
        PASSES.record(counter, mask);
    }
}

#[cfg(test)]
mod tests {
    use super::ScenePasses;
    use crate::render_pacing::SCENE_COUNTER;

    #[test]
    fn partial_passes_stay_distinct_and_only_the_live_renderer_counts() {
        let passes = ScenePasses::default();
        passes.record(SCENE_COUNTER + 4, 7);
        for mask in [1, 2, 1, 0, 7, 7, 7, 3] {
            passes.record(SCENE_COUNTER, mask);
        }
        assert_eq!(passes.totals(), [3, 2, 1, 2]);
        passes.record(SCENE_COUNTER, 7);
        assert_eq!(passes.totals(), [4, 2, 1, 2]);
    }
}
