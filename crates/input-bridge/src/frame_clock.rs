//! Use the monotonic clock for 60 Hz guest interrupts. Flip delivery and
//! GPU submission remain under the frame thread's original ownership.
#[cfg(windows)]
#[allow(unsafe_code)]
mod windows_wait;

use std::time::Duration;
#[cfg(windows)]
use std::time::Instant;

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

    fn wait_time(&self, elapsed: Duration) -> Duration {
        let remaining = (self.next * SECOND).saturating_sub(elapsed.as_nanos() * HZ);
        // Poll a quiet FIFO between ticks. An actual kick still wakes us early.
        Duration::from_nanos(remaining.div_ceil(HZ).min(2_000_000) as u64)
    }
}

#[cfg(windows)]
struct Clock {
    wait: Option<windows_wait::WakeTimer>,
    start: Instant,
    ticks: Vblank,
}

#[cfg(windows)]
thread_local! {
    static CLOCK: std::cell::RefCell<Clock> = {
        windows_wait::preserve_timer_resolution();
        std::cell::RefCell::new(Clock {
            wait: windows_wait::WakeTimer::new(), start: Instant::now(), ticks: Vblank::default()
        })
    };
}

// The frame thread lends the SDK event and its fallback wait for this call.
#[cfg(windows)]
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn band_wait_vblank(
    fallback: extern "C" fn(u32),
    event: extern "C" fn() -> *mut std::ffi::c_void,
) -> u32 {
    CLOCK.with_borrow_mut(|clock| {
        let delay = clock.ticks.wait_time(clock.start.elapsed());
        if !delay.is_zero()
            && !clock
                .wait
                .as_ref()
                .is_some_and(|timer| timer.wait(event(), delay))
        {
            fallback(delay.as_nanos().div_ceil(1_000_000) as u32);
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
            assert!((1..=2_000_000).contains(&clock.wait_time(now).as_nanos()));
        }
        assert_eq!(ticks, 3600);
        assert!(clock.wait_time(Duration::from_secs(60)).is_zero());
    }

    #[test]
    fn an_early_command_does_not_round_the_next_tick_to_milliseconds() {
        let mut clock = Vblank::default();
        assert_eq!(clock.consume(Duration::ZERO), 1);
        assert_eq!(clock.wait_time(Duration::ZERO), Duration::from_millis(2));
        assert_eq!(clock.consume(Duration::from_millis(16)), 0);
        assert_eq!(
            clock.wait_time(Duration::from_millis(16)),
            Duration::from_nanos(666_667)
        );
        assert_eq!(clock.consume(Duration::from_nanos(16_666_666)), 0);
        assert_eq!(
            clock.wait_time(Duration::from_nanos(16_666_666)),
            Duration::from_nanos(1)
        );
        assert_eq!(clock.consume(Duration::from_nanos(16_666_667)), 1);
    }

    #[test]
    fn long_suspension_resynchronizes_after_one_bounded_batch() {
        let mut clock = Vblank::default();
        assert_eq!(clock.consume(Duration::ZERO), 1);
        assert_eq!(clock.consume(Duration::from_secs(80)), 240);
        assert_eq!(clock.consume(Duration::from_secs(80)), 0);
    }
}
