//! BLES00532 waits on the Rnd blank counter before submitting a new frame.
//! Only replace a standard one-blank wait. Preserve special intervals and
//! every clock driving simulation, input, audio and the note watcher.
#[cfg(any(windows, test))]
mod rhythm_trace;

fn render_interval(requested: u32, playing: bool, uncapped: bool) -> u32 {
    if requested == 1 && playing && uncapped {
        0
    } else {
        requested
    }
}

/// Called by the PPU render thread. Never block it on an input callback.
/// If the active screen cannot be validated, retain the guest interval.
#[cfg(windows)]
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn band_render_interval(requested: u32) -> u32 {
    let Ok(input) = crate::INPUT.try_lock() else {
        return requested;
    };
    let playing = input.menu.playing();
    let uncapped = input.display.current.uncapped_gameplay;
    crate::animation::set_uncapped_play(playing && uncapped);
    render_interval(requested, playing, uncapped)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_active_gameplay_releases_the_standard_wait() {
        for playing in [false, true] {
            for uncapped in [false, true] {
                for requested in [0, 2, 3, u32::MAX] {
                    assert_eq!(render_interval(requested, playing, uncapped), requested);
                }
            }
        }
        assert_eq!(render_interval(1, true, false), 1);
        assert_eq!(render_interval(1, false, true), 1);
        assert_eq!(render_interval(1, true, true), 0);
    }
}
