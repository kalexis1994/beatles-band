//! The BLES00532 Multistream writer owns the next free slot. The read
//! cursor always belongs to cellAudio. Never move it or change its clock.
const BLOCKS: u64 = 8;
const RESERVE: u64 = 4;

fn lead(read: u64, write: u64, blocks: u64) -> Option<u64> {
    if blocks != BLOCKS || read >= blocks || write >= blocks {
        return None;
    }
    Some((write + BLOCKS - read) % BLOCKS)
}

/// The original 1 ms poll is useful only while the reserve is full.
/// Leave initialization (write = -1) and unknown layouts to the guest.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn band_multistream_wait(read: u64, write: u64, blocks: u64) -> bool {
    lead(read, write, blocks).is_none_or(|queued| queued == RESERVE)
}

/// A four-block writer cannot have queued five to seven blocks. The reader
/// passed it during a stall. Resume one slot ahead of the live read to avoid
/// racing the consumer, including when the stall happened inside the DSP.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn band_multistream_slot(read: u64, write: u64, blocks: u64) -> u64 {
    if lead(read, write, blocks).is_some_and(|queued| queued > RESERVE) {
        (read + 1) % BLOCKS
    } else {
        write
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ordinary_output_keeps_its_order_and_four_block_latency() {
        for read in 0..BLOCKS {
            for queued in 0..=RESERVE {
                let write = (read + queued) % BLOCKS;
                assert_eq!(band_multistream_slot(read, write, BLOCKS), write);
                assert_eq!(
                    band_multistream_wait(read, write, BLOCKS),
                    queued == RESERVE
                );
            }
        }
    }

    #[test]
    fn late_producer_refills_before_the_ring_wraps_again() {
        for start in 0..BLOCKS {
            for missed in 1..=3 {
                let stale = (start + RESERVE) % BLOCKS;
                let read = (stale + missed) % BLOCKS;
                assert!(!band_multistream_wait(read, stale, BLOCKS));
                let mut write = band_multistream_slot(read, stale, BLOCKS);
                assert_eq!(write, (read + 1) % BLOCKS);
                for _ in 1..RESERVE {
                    assert!(!band_multistream_wait(read, write, BLOCKS));
                    write = (write + 1) % BLOCKS;
                }
                assert!(band_multistream_wait(read, write, BLOCKS));
            }
        }
    }

    #[test]
    fn delayed_vocal_mix_recovers_at_copy_time_and_refills_without_sleeping() {
        for read in 0..BLOCKS {
            let write = (read + 1) % BLOCKS;
            assert!(!band_multistream_wait(read, write, BLOCKS));
            // The device takes two blocks while the effect runs.
            let after_mix = (read + 2) % BLOCKS;
            let slot = band_multistream_slot(after_mix, write, BLOCKS);
            assert_eq!(slot, (after_mix + 1) % BLOCKS);
            assert!(!band_multistream_wait(
                after_mix,
                (slot + 1) % BLOCKS,
                BLOCKS
            ));
        }
    }

    #[test]
    fn startup_and_unsupported_rings_preserve_the_original_poll() {
        for (read, write, size) in [(1, u64::MAX, 8), (8, 1, 8), (2, 1, 16), (1, 1, 0)] {
            assert!(band_multistream_wait(read, write, size));
            assert_eq!(band_multistream_slot(read, write, size), write);
        }
    }
}
