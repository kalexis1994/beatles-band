//! BLES00532 waits on the Rnd blank counter before submitting a new frame.
//! Only replace a standard one-blank wait. Preserve special intervals and
//! every clock driving simulation, input, audio and the note watcher.
mod limiter;
#[cfg(any(windows, test))]
mod rhythm_trace;
use crate::display::FrameLimit;
#[cfg(any(target_os = "linux", test))]
pub(crate) mod vulkan;

// Rnd owns the BLES00532 process counter. Its normal full draw branch
// consumes a span below two. Preserve the shot rate and the counter itself
// so film animation, locked captures and scene resets retain their meaning.
const SCENE_COUNTER: u32 = crate::animation::RENDERER + 0x118;

fn scene_span(counter: u32, rate: u32, span: u32, playing: bool) -> u32 {
    if playing && counter == SCENE_COUNTER && rate == 30 && span == 2 {
        1
    } else {
        span
    }
}

#[cfg(any(windows, target_os = "linux"))]
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn band_scene_span(counter: u32, rate: u32, span: u32) -> u32 {
    scene_span(counter, rate, span, crate::animation::timed_play())
}

fn render_interval(requested: u32, playing: bool, limit: FrameLimit) -> (u32, FrameLimit) {
    if !playing || requested != 1 {
        return (requested, FrameLimit::Unlimited);
    }
    (0, limit)
}

/// Called by the PPU render thread. Never block it on an input callback.
/// If the active screen cannot be validated, retain the guest interval.
#[cfg(any(windows, target_os = "linux"))]
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn band_render_interval(requested: u32) -> u32 {
    let (playing, limit) = crate::INPUT
        .try_lock()
        .map(|input| (input.menu.playing(), input.display.current.frame_limit))
        .unwrap_or((false, FrameLimit::Unlimited));
    // A combined film pass can poll effects twice as often even at 60 Hz.
    #[cfg(windows)]
    crate::animation::set_timed_play(playing);
    let (interval, pacing) = render_interval(requested, playing, limit);
    limiter::pace(pacing);
    interval
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_live_renderers_two_frame_film_cycle_is_combined() {
        assert_eq!(scene_span(SCENE_COUNTER, 30, 2, true), 1);
        assert_eq!(scene_span(SCENE_COUNTER, 30, 2, false), 2);
        assert_eq!(scene_span(SCENE_COUNTER + 4, 30, 2, true), 2);
        for rate in [0, 24, 60, u32::MAX] {
            assert_eq!(scene_span(SCENE_COUNTER, rate, 2, true), 2);
        }
        for span in [0, 1, 3, u32::MAX] {
            assert_eq!(scene_span(SCENE_COUNTER, 30, span, true), span);
        }
    }

    #[test]
    fn only_active_gameplay_releases_the_standard_wait() {
        for playing in [false, true] {
            for limit in [
                FrameLimit::Fps30,
                FrameLimit::Fps60,
                FrameLimit::Fps120,
                FrameLimit::Unlimited,
            ] {
                for requested in [0, 2, 3, u32::MAX] {
                    assert_eq!(
                        render_interval(requested, playing, limit),
                        (requested, FrameLimit::Unlimited)
                    );
                }
                assert_eq!(render_interval(1, false, limit), (1, FrameLimit::Unlimited));
            }
        }
        for limit in [
            FrameLimit::Fps30,
            FrameLimit::Fps60,
            FrameLimit::Fps120,
            FrameLimit::Unlimited,
        ] {
            assert_eq!(render_interval(1, true, limit), (0, limit));
        }
    }
}
