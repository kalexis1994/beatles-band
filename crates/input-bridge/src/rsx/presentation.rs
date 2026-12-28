//! The clock can observe a request counter change and then consume the
//! same pending flip. A second swap would block on another GPU fence.
use crate::performance::Stage;
use std::{cell::Cell, sync::LazyLock};

/// Only gameplay can advance the CPU before retiring the last presentation.
/// The adapter must reserve fresh ranges and wait before reclaiming old ones.
fn can_overlap(stage: Stage, gameplay: bool, changing_output: bool) -> bool {
    matches!(stage, Stage::Playing(_)) && gameplay && !changing_output
}

#[unsafe(no_mangle)]
pub extern "C" fn band_overlap_present() -> bool {
    static ENABLED: LazyLock<bool> =
        LazyLock::new(|| std::env::var_os("BAND_SYNC_PRESENT").is_none());
    *ENABLED
        && crate::INPUT.try_lock().is_ok_and(|input| {
            can_overlap(
                input.stage,
                input.menu.playing(),
                input.display.pending.is_some(),
            )
        })
}

#[derive(Clone, Copy, PartialEq)]
#[repr(C)]
pub struct Presentation {
    write_serial: u64,
    frame: u32,
    request: u32,
    buffer: u32,
}

thread_local! {
    static PRESENTED: Cell<Option<Presentation>> = const { Cell::new(None) };
}

#[unsafe(no_mangle)]
pub extern "C" fn band_is_repeat(current: Presentation) -> u32 {
    u32::from(current.request != 0 && current.write_serial != 0 && PRESENTED.get() == Some(current))
}

#[unsafe(no_mangle)]
pub extern "C" fn band_record_present(current: Presentation) {
    PRESENTED.set(Some(current));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_active_gameplay_with_unchanged_output_can_overlap() {
        let mut bytes = [0; 64];
        bytes[..4].copy_from_slice(b"song");
        let song = crate::performance::Song::parse(bytes).unwrap();
        for stage in [Stage::Idle, Stage::Selected(song), Stage::Loading(song)] {
            assert!(!can_overlap(stage, true, false));
        }
        let stage = Stage::Playing(song);
        assert!(!can_overlap(stage, false, false));
        assert!(!can_overlap(stage, true, true));
        assert!(can_overlap(stage, true, false));
    }

    #[test]
    fn pending_flip_reuses_the_counter_notification_but_never_an_unwritten_target() {
        let mut completed = Presentation {
            write_serial: 0,
            frame: 11,
            request: 3,
            buffer: 0,
        };
        band_record_present(completed);
        assert_eq!(band_is_repeat(completed), 0);
        completed.write_serial = 319;
        band_record_present(completed);
        assert_eq!(band_is_repeat(completed), 1);
        let next = Presentation {
            frame: 12,
            buffer: 1,
            request: 4,
            ..completed
        };
        assert_eq!(band_is_repeat(next), 0);
        band_record_present(next);
        assert_eq!(band_is_repeat(completed), 0);
    }

    #[test]
    fn suppresses_only_a_repeat_of_a_completed_request() {
        assert_eq!(size_of::<Presentation>(), 24);
        let shown = Presentation {
            write_serial: 32,
            frame: 4,
            request: 5,
            buffer: 1,
        };
        assert_eq!(band_is_repeat(shown), 0);
        band_record_present(shown);
        assert_eq!(band_is_repeat(shown), 1);
        for changed in [
            Presentation {
                write_serial: 33,
                ..shown
            },
            Presentation { frame: 5, ..shown },
            Presentation {
                request: 6,
                ..shown
            },
            Presentation { buffer: 0, ..shown },
        ] {
            assert_eq!(band_is_repeat(changed), 0);
        }
        let boot = Presentation {
            request: 0,
            ..shown
        };
        band_record_present(boot);
        assert_eq!(band_is_repeat(boot), 0);
    }
}
