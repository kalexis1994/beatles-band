//! Select an idle render target only when the fixed descriptor table is full.
//! Live Draw owns the resources and recycles their storage behind a queue fence.
const SLOTS: usize = 64;

/// The adapter lends its full table for this call. A display or resolve source
/// stays pinned even if the guest hasn't touched it for many frames.
#[unsafe(no_mangle)]
pub extern "C" fn band_idle_target(
    last_used: &[u32; SLOTS],
    pinned: u64,
    frame: u32,
    retained_frames: u32,
) -> u32 {
    // Protect the previous frame's history even after its commands retire.
    let protected_age = retained_frames.max(1);
    last_used
        .iter()
        .enumerate()
        .filter(|(slot, _)| pinned & (1_u64 << slot) == 0)
        .map(|(slot, used)| (slot, frame.wrapping_sub(*used)))
        .filter(|(_, age)| *age > protected_age)
        .max_by_key(|(_, age)| *age)
        .map_or(u32::MAX, |(slot, _)| slot as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_resolve_history_and_recording_slots_survive_pressure() {
        let mut used = [50; SLOTS];
        used[63] = 0;
        used[3] = 1;
        used[9] = 49;
        used[12] = 44;
        let pinned = (1 << 63) | (1 << 3);
        assert_eq!(band_idle_target(&used, pinned, 50, 6), u32::MAX);
        assert_eq!(band_idle_target(&used, pinned, 50, 5), 12);
        used[12] = 50;
        assert_eq!(band_idle_target(&used, pinned, 50, 0), u32::MAX);
    }

    #[test]
    fn repeated_song_changes_recycle_the_oldest_slot_across_frame_wrap() {
        let mut used = [u32::MAX - 64; SLOTS];
        for (slot, frame) in used.iter_mut().zip(u32::MAX - 63..=u32::MAX) {
            *slot = frame;
        }
        for frame in 0..1024 {
            let slot = band_idle_target(&used, 0, frame, 7);
            assert_eq!(slot, frame % 64);
            used[slot as usize] = frame;
        }
    }
}
