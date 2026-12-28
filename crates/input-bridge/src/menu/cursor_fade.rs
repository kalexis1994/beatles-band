//! Follow the active screen, independently of motion and prompt devices.
use super::layout::Layout;
use std::time::Instant;

const STEPS: u32 = 8;
const FADE_MS: u128 = 120;

#[derive(Default)]
pub(super) struct CursorFade {
    started: Option<Instant>,
}

impl CursorFade {
    pub(super) fn observe(&mut self, layout: &Layout, now: Instant) {
        // An empty transition snapshot must not flash the arrow over a song.
        if layout.screen == 0 {
            return;
        }
        if layout.playing() {
            self.started.get_or_insert(now);
        } else {
            // The pause menu needs a visible pointer on its first frame.
            self.started = None;
        }
    }

    fn frame(&self, now: Instant) -> u32 {
        let Some(started) = self.started else {
            return STEPS;
        };
        let elapsed = now
            .saturating_duration_since(started)
            .as_millis()
            .min(FADE_MS);
        STEPS - (elapsed * u128::from(STEPS) / FADE_MS) as u32
    }
}

/// The window owns the prebuilt cursor frames. Zero hides the OS cursor.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn band_cursor_frame() -> u32 {
    crate::state().menu.cursor.frame(Instant::now())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::layout::ScreenKind;
    use std::time::Duration;

    #[test]
    fn gameplay_stays_hidden_through_transitions_and_pause_restores_immediately() {
        let mut fade = CursorFade::default();
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let screen = |kind| Layout {
            kind,
            screen: 123,
            ..Layout::default()
        };
        let game = screen(ScreenKind::Gameplay);
        assert_eq!(fade.frame(start), 8);
        fade.observe(&game, start);
        fade.observe(&game, at(55));
        assert_eq!(fade.frame(at(60)), 4);
        fade.observe(&Layout::default(), at(70));
        assert_eq!(fade.frame(at(120)), 0);
        fade.observe(&game, at(800));
        assert_eq!(fade.frame(at(800)), 0);
        fade.observe(&screen(ScreenKind::Pause), at(850));
        assert_eq!(fade.frame(at(850)), 8);
        fade.observe(&game, at(900));
        assert_eq!(fade.frame(at(1020)), 0);
        fade.observe(&screen(ScreenKind::Menu), at(1040));
        assert_eq!(fade.frame(at(1040)), 8);
    }
}
