//! Keep Steam attached to the game process for the lifetime of the session.
#![forbid(unsafe_code)]

#[cfg(target_os = "linux")]
fn main() -> std::io::Result<()> {
    use boot_check::linux_startup::session_log;
    use std::os::unix::process::CommandExt;

    if std::env::args_os()
        .skip(1)
        .eq([session_log::WRITER_ARGUMENT])
    {
        return session_log::forward(std::io::stdin().lock(), std::io::stdout().lock());
    }
    let Some(mut game) = boot_check::linux_startup::installed_game()? else {
        return Ok(());
    };
    Err(game.exec())
}

#[cfg(not(target_os = "linux"))]
fn main() -> std::io::Result<()> {
    Err(std::io::Error::other("This launcher requires Linux."))
}
