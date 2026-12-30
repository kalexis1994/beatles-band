use crate::game_process::GameProcess;
use anyhow::{Context, Result, ensure};
use desktop_updates::service;
use std::{
    env,
    fs::File,
    io::Write,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

// CreateProcess can succeed even when the new executable aborts in startup.
// Only the independent helper waits. The game owns its lifetime afterwards.
fn check_startup(mut child: Child) -> Result<()> {
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            ensure!(status.success(), "Game exited during restart: {status}");
            return Ok(());
        }
        if start.elapsed() >= Duration::from_secs(5) {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn restart(game: &Path, cache: &Path) -> Result<()> {
    // Never inherit the readiness pipe or the previous session's log handles.
    let log = File::create(cache.join("restart.log"))
        .map(Stdio::from)
        .unwrap_or_else(|_| Stdio::null());
    let child = Command::new(game)
        .current_dir(game.parent().context("Missing game folder")?)
        .env("BAND_RESUME_SETUP", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(log)
        .spawn()?;
    check_startup(child)
}

pub fn start() -> Result<()> {
    let args = env::args().skip(1).collect::<Vec<_>>();
    // The old helper has already verified the MSI and completed its upgrade.
    // It can only reopen the old filename, so hand off to the installed game.
    if args.is_empty() && env::var_os("BAND_RESUME_SETUP").as_deref() == Some("1".as_ref()) {
        let root = service::cache()?;
        let game = service::installed_game()?;
        ensure!(
            env::current_exe()?.canonicalize()?
                == game.with_file_name("TheBeatleBand.exe").canonicalize()?,
            "Unexpected restart helper"
        );
        return report_result(restart(&game, &root), &root);
    }
    let [action, version, pid] = args.as_slice() else {
        anyhow::bail!("Missing update arguments")
    };
    ensure!(action == "--apply", "Unexpected operation");
    let game = GameProcess::open(pid.parse()?)?;
    let path = service::installed_game()?;
    ensure!(
        game.image()?.canonicalize()? == path.canonicalize()?,
        "Unexpected game process"
    );
    let root = service::cache()?;
    let release = service::expected(&root, version)?;
    let (msi, _lock) = service::package(&root, &release)?;
    let windows = env::var_os("SystemRoot").context("Missing Windows directory")?;
    let installer = PathBuf::from(windows).join("System32/msiexec.exe");
    ensure!(installer.is_file(), "Windows Installer unavailable");
    let mut pipe = std::io::stdout().lock();
    pipe.write_all(&[1])?;
    pipe.flush()?;
    drop(pipe);
    let result = (|| -> Result<()> {
        ensure!(game.exited(60_000), "Game did not close");
        let status = Command::new(installer)
            .arg("/i")
            .arg(&msi)
            .args(["/passive", "/norestart", "BANDUPDATE=1", "/log"])
            .arg(root.join("install.log"))
            .stdout(Stdio::null())
            .status()?;
        ensure!(
            status.success(),
            "Installation failed or needs an OS restart: {status}"
        );
        let updated = service::installed_game()?;
        ensure!(updated == path, "Installation folder changed");
        restart(&updated, &root)
    })();
    report_result(result, &root)
}

fn report_result(result: Result<()>, root: &Path) -> Result<()> {
    if let Err(error) = &result {
        if let Ok(mut file) = File::options()
            .create(true)
            .append(true)
            .open(root.join("restart.log"))
        {
            let _ = writeln!(file, "[updates] {error:#}");
        }
        rfd::MessageDialog::new()
            .set_title("The Beatle Band")
            .set_description(crate::update_text::failure(root))
            .set_level(rfd::MessageLevel::Error)
            .show();
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_successful_spawn_does_not_hide_a_startup_failure() -> Result<()> {
        // Use the test harness itself as a short-lived child. Listing tests
        // succeeds and an invalid argument exits with an error.
        for (argument, success) in [("--invalid-restart-probe", false), ("--list", true)] {
            let child = Command::new(env::current_exe()?)
                .arg(argument)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()?;
            assert_eq!(check_startup(child).is_ok(), success);
        }
        Ok(())
    }
}
