//! Keep Steam attached to the game process for the lifetime of the session.
#![forbid(unsafe_code)]

#[cfg(target_os = "linux")]
fn main() -> std::io::Result<()> {
    use std::os::unix::process::CommandExt;

    let mut game = boot_check::linux_startup::installed_game()?;
    Err(game.exec())
}

#[cfg(not(target_os = "linux"))]
fn main() -> std::io::Result<()> {
    Err(std::io::Error::other("This launcher requires Linux."))
}
