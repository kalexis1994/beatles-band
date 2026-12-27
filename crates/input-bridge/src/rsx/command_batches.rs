//! Start GPU work while the renderer is still translating the rest of a frame.
//! The normal flush remains responsible for fencing and resource retirement.
use std::sync::LazyLock;

// On the 1080p stage, 48 draws take about two milliseconds to record.
// Bound the number of lists allocated between two full flushes.
const DRAWS_PER_BATCH: u32 = 48;
const MAX_EARLY_SUBMISSIONS: u32 = 8;

fn batch_complete(draws_since_flush: u32) -> bool {
    draws_since_flush != 0
        && draws_since_flush <= DRAWS_PER_BATCH * MAX_EARLY_SUBMISSIONS
        && draws_since_flush.is_multiple_of(DRAWS_PER_BATCH)
}

#[unsafe(no_mangle)]
pub extern "C" fn band_submit_draw_batch(draws_since_flush: u32) -> u32 {
    static ENABLED: LazyLock<bool> =
        LazyLock::new(|| std::env::var_os("BAND_SINGLE_DRAW_LIST").is_none());
    u32::from(batch_complete(draws_since_flush) && *ENABLED)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_complete_batches_submit_before_the_fence() {
        assert!(!batch_complete(0));
        assert!(!batch_complete(DRAWS_PER_BATCH - 1));
        assert!(batch_complete(DRAWS_PER_BATCH));
        assert!(!batch_complete(DRAWS_PER_BATCH + 1));
        assert_eq!(
            (1..=4096).filter(|&draw| batch_complete(draw)).count(),
            MAX_EARLY_SUBMISSIONS as usize
        );
        assert!(!batch_complete(u32::MAX));
    }
}
