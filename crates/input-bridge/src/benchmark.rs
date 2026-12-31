//! Diagnostic builds only. Replay a small menu vocabulary inside this process.
//! No system input is generated and no input file is read during gameplay.
use std::{
    cell::Cell,
    fs,
    io::Write,
    path::Path,
    sync::{LazyLock, Once},
    thread,
    time::Duration,
};

static ENABLED: LazyLock<bool> =
    LazyLock::new(|| std::env::var_os("BAND_BENCHMARK").as_deref() == Some("1".as_ref()));

pub(super) fn start() {
    static START: Once = Once::new();
    if *ENABLED {
        START.call_once(|| {
            let _ = thread::Builder::new()
                .name("benchmark-input".into())
                .spawn(replay);
        });
    }
}

fn replay() {
    let path = Path::new("benchmark.keys");
    while !Path::new("benchmark.playing").exists() {
        thread::sleep(Duration::from_millis(75));
        let Ok(message) = fs::read_to_string(path) else {
            continue;
        };
        if fs::remove_file(path).is_err() {
            continue;
        }
        for action in message.split_whitespace().take(8) {
            #[cfg(windows)]
            if let Some(control) = action.strip_prefix("usb-") {
                if !crate::gamepads::virtual_usb(control, true) {
                    report(format!("USB guitar unavailable: {control}"));
                    break;
                }
                thread::sleep(Duration::from_millis(150));
                crate::gamepads::virtual_usb(control, false);
                thread::sleep(Duration::from_millis(300));
                continue;
            }
            let key = match action {
                "back" => 27,
                "confirm" => 13,
                #[cfg(windows)]
                "guitar-confirm" => u16::from(crate::gamepads::menu_frets()[0]),
                #[cfg(windows)]
                "guitar-back" => u16::from(crate::gamepads::menu_frets()[1]),
                "start" => 32,
                "select" => 9,
                "left" => 37,
                "right" => 39,
                "up" => 38,
                "down" => 40,
                _ => break,
            };
            super::exports::band_control_event(key, true);
            thread::sleep(Duration::from_millis(115));
            super::exports::band_control_event(key, false);
            thread::sleep(Duration::from_millis(275));
        }
    }
}

#[cfg(target_os = "linux")]
pub(crate) fn selected_song(symbol: &str) {
    if *ENABLED {
        let _ = std::io::stderr().write_all(format!("[pipeline-trace] song={symbol}\n").as_bytes());
    }
}

pub(crate) fn report(line: String) {
    if *ENABLED {
        let _ = std::io::stderr().write_all(format!("[benchmark] {line}\n").as_bytes());
    }
}

pub(crate) fn screen(id: u32, bytes: &[u8]) {
    thread_local! {static LAST: Cell<u32> = const {Cell::new(0)};}
    if !*ENABLED || LAST.with(|last| last.replace(id)) == id {
        return;
    }
    let Some(end) = bytes.iter().position(|&b| b == 0) else {
        return;
    };
    if bytes[..end]
        .iter()
        .all(|b| b.is_ascii_alphanumeric() || *b == b'_')
    {
        #[cfg(windows)]
        crate::gamepads::trial::screen(&bytes[..end]);
        report(format!("screen {}", String::from_utf8_lossy(&bytes[..end])));
    }
}
