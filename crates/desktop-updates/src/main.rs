//! Runs from a versioned cache directory only after explicit confirmation.
#![cfg_attr(windows, windows_subsystem = "windows")]
#[cfg(windows)]
mod game_process;
#[cfg(windows)]
mod launcher;
#[cfg(windows)]
mod update_text;

#[cfg(windows)]
fn main() {
    if let Err(error) = launcher::start() {
        eprintln!("[updates] {error:#}");
        std::process::exit(1)
    }
}
#[cfg(not(windows))]
fn main() {}
