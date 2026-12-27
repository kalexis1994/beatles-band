//! The clock can observe a request counter change and then consume the
//! same pending flip. A second swap would block on another GPU fence.
use std::cell::Cell;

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
    u32::from(current.request != 0 && PRESENTED.get() == Some(current))
}

#[unsafe(no_mangle)]
pub extern "C" fn band_record_present(current: Presentation) {
    PRESENTED.set(Some(current));
}

#[cfg(test)]
mod tests {
    use super::*;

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
