//! The game services adapter lends the runtime's ordinary filesystem reader
//! during boot, after the title metadata is available. No file I/O under the
//! input mutex and no mandatory runtime symbols in standalone input tests.
use song_library::quickplay::publish;
use std::{
    ffi::{CString, c_char},
    path::{Path, PathBuf},
};

pub(crate) fn library() -> PathBuf {
    std::env::var_os("BAND_CONTROLS_FILE")
        .map(|p| PathBuf::from(p).with_file_name("songs"))
        .unwrap_or_else(|| PathBuf::from("songs"))
}

type Reader = unsafe extern "C" fn(*const c_char, *mut c_char, usize) -> *const c_char;

// SAFETY: the native boot adapter passes the SDK function declared in
// edat.h and keeps it alive for the entire synchronous publication.
#[unsafe(no_mangle)]
pub extern "C" fn band_prepare_songs(reader: Reader) {
    let Some(root) = std::env::var_os("PS3_HDD0_ROOT") else {
        return;
    };
    let game_data = PathBuf::from(root).join("game/BLES00532/USRDIR");
    match publish(&library(), &game_data, |path| chart_available(reader, path)) {
        Ok(report) => crate::state().quickplay_songs = report,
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
