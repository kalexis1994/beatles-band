//! Steam's game mode accepts keyboard requests via its running client.
//! Use the SDL keyboard on other desktops when the driver provides one.
use std::{
    env,
    process::{Command, Stdio},
    thread,
};

pub(super) fn request(open: bool) {
    if env::var_os("SteamGameId").is_none() {
        return;
    }
    let uri = if open {
        "steam://open/keyboard"
    } else {
        "steam://close/keyboard"
    };
    let result = Command::new("steam")
        .arg(uri)
        .env_remove("LD_PRELOAD")
        .env_remove("LD_LIBRARY_PATH")
        .env("STEAM_RUNTIME_LOGGER", "0")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .spawn();
    let mut process = match result {
        Ok(child) => child,
        Err(err) => {
            eprintln!("[profile] Cannot request Steam keyboard: {err}");
            return;
        }
    };
    let _ = thread::Builder::new()
        .name("steam-keyboard".into())
        .spawn(move || {
            if let Ok(status) = process.wait()
                && !status.success()
            {
                eprintln!("[profile] Steam keyboard request failed: {status}");
            }
        });
}
