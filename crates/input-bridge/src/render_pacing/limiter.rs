//! Pace only the render thread. A late frame can skip a deadline, but
//! must never create a backlog of catch-up frames.
use crate::display::FrameLimit;
use std::time::{Duration, Instant};

#[derive(Default)]
struct Schedule {
    target: Option<(FrameLimit, Duration)>,
}

impl Schedule {
    fn advance(&mut self, limit: FrameLimit, now: Duration) -> Duration {
        let Some(fps) = limit.fps() else {
            self.target = None;
            return Duration::ZERO;
        };
        let period = Duration::from_nanos(1_000_000_000 / u64::from(fps));
        let deadline = self
            .target
            .filter(|&(previous, _)| limit == previous)
            .map_or(now, |(_, due)| due);
        let wait = deadline.saturating_sub(now);
        // A missed deadline starts a fresh interval. Small wake-up errors
        // otherwise accumulate on every frame.
        let next = if now >= deadline + period {
            now + period
        } else {
            deadline + period
        };
        self.target = Some((limit, next));
        wait
    }
}

pub(super) fn pace(limit: FrameLimit) {
    thread_local! {
        static CLOCK: (Instant, std::cell::RefCell<Schedule>) = (Instant::now(), Default::default());
    }
    let wait =
        CLOCK.with(|(start, schedule)| schedule.borrow_mut().advance(limit, start.elapsed()));
    if !wait.is_zero() {
        std::thread::sleep(wait);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deadlines_account_for_work_and_reset_after_a_stall_or_mode_change() {
        let mut clock = Schedule::default();
        let ms = Duration::from_millis;
        assert_eq!(clock.advance(FrameLimit::Fps30, ms(0)), ms(0));
        assert_eq!(
            clock.advance(FrameLimit::Fps30, ms(10)).as_nanos(),
            23_333_333
        );
        assert_eq!(clock.advance(FrameLimit::Fps30, ms(250)), ms(0));
        assert_eq!(
            clock.advance(FrameLimit::Fps30, ms(251)).as_nanos(),
            32_333_333
        );
        assert_eq!(clock.advance(FrameLimit::Fps120, ms(252)), ms(0));
        assert_eq!(
            clock.advance(FrameLimit::Fps120, ms(254)).as_nanos(),
            6_333_333
        );
        assert_eq!(clock.advance(FrameLimit::Unlimited, ms(255)), ms(0));
        assert_eq!(clock.advance(FrameLimit::Fps120, ms(256)), ms(0));
    }
}
