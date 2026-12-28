//! The PPU render thread owns both the frame interval and the animation
//! cursors. The read callback is borrowed synchronously and never stored.
use super::steps::{self, AnimationClocks, Effect};
use super::timeline;
use std::cell::RefCell;

type ReadWord = extern "C" fn(u32) -> u32;

thread_local! {
    static ACTIVE: RefCell<Option<AnimationClocks>> = const { RefCell::new(None) };
}

pub(crate) fn set_uncapped_play(active: bool) {
    ACTIVE.with_borrow_mut(|state| {
        if active {
            state.get_or_insert_with(AnimationClocks::default);
        } else {
            *state = None;
        }
    });
}

fn advance(effect: Effect, object: u32, read: ReadWord) -> u32 {
    ACTIVE.with_borrow_mut(|state| {
        let Some(clocks) = state else { return 1 };
        let Some(time) = timeline::sample(|address| read(address)) else {
            clocks.clear();
            return 1;
        };
        clocks.advance(effect, object, time)
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn band_strand_steps(object: u32, read: ReadWord) -> u32 {
    advance(Effect::Strand, object, read)
}

#[unsafe(no_mangle)]
pub extern "C" fn band_camera_steps(object: u32, read: ReadWord) -> u32 {
    advance(Effect::Camera, object, read)
}

#[unsafe(no_mangle)]
pub extern "C" fn band_flare_progress(
    object: u32,
    current: u32,
    next: u32,
    maximum: u32,
    read: ReadWord,
) -> u32 {
    steps::fade(current, next, maximum, advance(Effect::Flare, object, read))
}

#[cfg(test)]
mod tests {
    use super::*;

    extern "C" fn frozen_scene(address: u32) -> u32 {
        match address {
            0x00cf_b740 => 0x00b0_9d00,
            0x00cf_b768 => 0x1150_4e64,
            0x00c1_66f8 => 30,
            0x00c1_6700 => 2,
            _ => 0,
        }
    }

    #[test]
    fn only_live_uncapped_play_holds_repeated_poses_and_exit_discards_history() {
        for _ in 0..2 {
            assert_eq!(band_camera_steps(1, frozen_scene), 1);
            set_uncapped_play(true);
            assert_eq!(band_camera_steps(1, frozen_scene), 1);
            set_uncapped_play(true);
            assert_eq!(band_camera_steps(1, frozen_scene), 0);
            assert_eq!(band_strand_steps(1, frozen_scene), 1);
            assert_eq!(band_strand_steps(1, frozen_scene), 0);
            assert_eq!(band_flare_progress(1, 2, 3, 5, frozen_scene), 3);
            assert_eq!(band_flare_progress(1, 3, 4, 5, frozen_scene), 3);
            set_uncapped_play(false);
            assert_eq!(band_flare_progress(1, 3, 4, 5, frozen_scene), 4);
        }
    }
}
