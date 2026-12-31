//! Diagnostic builds only. Compare the note watcher's input with the
//! mixer's sample cursor. A device queue can add a fixed playback offset.
use std::io::Write;
use std::sync::atomic::{AtomicU64, Ordering};

const BLOCK_MS: f64 = 256. * 1000. / 48000.;
static MIXED_BLOCKS: AtomicU64 = AtomicU64::new(0);

#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn band_mixed_blocks(count: u64) {
    MIXED_BLOCKS.store(count, Ordering::Relaxed);
}

#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn band_note_poll_time(song_ms: f64) {
    #[cfg(all(windows, feature = "song-benchmark"))]
    crate::gamepads::trial::tick(song_ms);
    use std::cell::Cell;
    thread_local! {
        static PREVIOUS: Cell<u64> = const { Cell::new(0) };
    }
    let blocks = MIXED_BLOCKS.load(Ordering::Relaxed);
    PREVIOUS.with(|last| {
        if blocks.abs_diff(last.get()) >= 187 && song_ms.is_finite() {
            last.set(blocks);
            let mix_ms = blocks as f64 * BLOCK_MS;
            // Submit one complete record alongside the native renderer diagnostics.
            let record = format!("[rhythm] mix_ms={mix_ms:.2} note_ms={song_ms:.2}\n");
            let _ = std::io::stderr().write_all(record.as_bytes());
        }
    });
}
