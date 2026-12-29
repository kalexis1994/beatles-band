//! Prepare the library at boot without holding the input mutex. Native packs
//! are opened by the title at song load, when its reader context is available.
use song_library::quickplay::publish;
use std::{
    ffi::{CString, c_char},
    path::{Path, PathBuf},
};

pub(crate) const GAME_TITLE_ID: &str = "BLES00532";

pub(crate) fn library() -> PathBuf {
    std::env::var_os("BAND_CONTROLS_FILE")
        .map(|p| PathBuf::from(p).with_file_name("songs"))
        .unwrap_or_else(|| PathBuf::from("songs"))
}

fn game_data() -> Option<PathBuf> {
    Some(
        PathBuf::from(std::env::var_os("PS3_HDD0_ROOT")?)
            .join("game")
            .join(GAME_TITLE_ID)
            .join("USRDIR"),
    )
}

pub(crate) fn refresh(
    entries: &[song_library::Entry],
) -> Result<song_library::quickplay::Report, song_library::Problem> {
    let root = game_data().ok_or_else(|| std::io::Error::other("Missing game data directory"))?;
    song_library::quickplay::publish_live(&library(), &root, entries)
}

type Reader = unsafe extern "C" fn(*const c_char, *mut c_char, usize) -> *const c_char;

// SAFETY: the boot adapter lends the runtime reader for this synchronous call.
#[unsafe(no_mangle)]
pub extern "C" fn band_prepare_songs(reader: Reader) {
    let start = std::time::Instant::now();
    let Some(game_data) = game_data() else {
        return;
    };
    match publish(&library(), &game_data, |path| chart_available(reader, path)) {
        Ok(report) => {
            eprintln!(
                "[songs] Quickplay snapshot game={GAME_TITLE_ID} packages={} elapsed_ms={}",
                report.len(),
                start.elapsed().as_millis()
            );
            crate::state().quickplay_songs = report;
        }
        Err(error) => eprintln!("[songs] Quickplay discovery failed - {error:?}"),
    }
}

fn chart_available(reader: Reader, path: &Path) -> bool {
    let Some(host) = path.to_str().and_then(|p| CString::new(p).ok()) else {
        return false;
    };
    let mut buffer = [0 as c_char; 2048];
    // SAFETY: the reader borrows the NUL-terminated path and writable buffer
    // only during this call. It returns the original path on failure. Never
    // dereference a returned pointer or send the raw container to the parser.
    let result = unsafe { reader(host.as_ptr(), buffer.as_mut_ptr(), buffer.len()) };
    result == buffer.as_ptr()
}

#[cfg(test)]
mod tests {
    use super::*;
    extern "C" fn unchanged(path: *const c_char, _: *mut c_char, _: usize) -> *const c_char {
        path
    }
    extern "C" fn resolved(
        _: *const c_char,
        buffer: *mut c_char,
        capacity: usize,
    ) -> *const c_char {
        if capacity >= 2048 {
            buffer
        } else {
            std::ptr::null()
        }
    }

    #[test]
    fn only_the_runtime_output_buffer_means_a_chart_is_available() {
        let path = Path::new("sample.mid.edat");
        assert!(!chart_available(unchanged, path));
        assert!(chart_available(resolved, path));
        assert!(!chart_available(resolved, Path::new("bad\0name")));
    }
}
