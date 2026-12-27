//! Use the monotonic clock for 60 Hz guest interrupts. Flip delivery and
//! GPU submission remain under the frame thread's original ownership.
use std::time::{Duration, Instant};

const HZ: u128 = 60;
const SECOND: u128 = 1_000_000_000;
const MAX_CATCH_UP: u128 = 240;

#[derive(Default)]
struct Vblank {
    next: u128,
}

impl Vblank {
    fn consume(&mut self, elapsed: Duration) -> u32 {
        let due = elapsed.as_nanos() * HZ / SECOND + 1;
        let count = due.saturating_sub(self.next);
        self.next = self.next.max(due);
        count.min(MAX_CATCH_UP) as u32
    }

    fn wait_ms(&self, elapsed: Duration) -> u32 {
        let remaining = (self.next * SECOND).saturating_sub(elapsed.as_nanos() * HZ);
        // Poll a quiet FIFO between ticks. An actual kick still wakes us early.
        remaining.div_ceil(HZ * 1_000_000).min(2) as u32
    }
}

struct Clock {
    start: Instant,
    ticks: Vblank,
}

thread_local! {
    static CLOCK: std::cell::RefCell<Clock> = std::cell::RefCell::new(Clock {
        start: Instant::now(), ticks: Vblank::default()
    });
}

// The frame thread lends its synchronous FIFO wait function for this call.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn band_wait_vblank(wait: extern "C" fn(u32)) -> u32 {
    CLOCK.with_borrow_mut(|clock| {
        let ms = clock.ticks.wait_ms(clock.start.elapsed());
        if ms > 0 {
            wait(ms);
        }
        clock.ticks.consume(clock.start.elapsed())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fractional_period_does_not_drift_or_duplicate_early_kicks() {
        let mut clock = Vblank::default();
        let mut ticks = 0;
        for ms in 0..60_000 {
            let now = Duration::from_millis(ms);
            ticks += clock.consume(now);
            assert_eq!(clock.consume(now), 0);
            assert!((1..=2).contains(&clock.wait_ms(now)));
        }
        assert_eq!(ticks, 3600);
        assert_eq!(clock.wait_ms(Duration::from_secs(60)), 0);
    }

    #[test]
    fn long_suspension_resynchronizes_after_one_bounded_batch() {
        let mut clock = Vblank::default();
        assert_eq!(clock.consume(Duration::ZERO), 1);
        assert_eq!(clock.consume(Duration::from_secs(80)), 240);
        assert_eq!(clock.consume(Duration::from_secs(80)), 0);
    }
}
