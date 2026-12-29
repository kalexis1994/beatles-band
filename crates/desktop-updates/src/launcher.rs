use crate::game_process::GameProcess;
use anyhow::{Context, Result, ensure};
use desktop_updates::service;
use std::{env, io::Write, path::PathBuf, process::Command};

pub fn start() -> Result<()> {
    let args = env::args().skip(1).collect::<Vec<_>>();
    // The old helper has already verified the MSI and completed its upgrade.
    // It can only reopen the old filename, so hand off to the installed game.
    if args.is_empty() && env::var_os("BAND_RESUME_SETUP").as_deref() == Some("1".as_ref()) {
        let game = service::installed_game()?;
        ensure!(
            env::current_exe()?.canonicalize()?
                == game.with_file_name("TheBeatleBand.exe").canonicalize()?,
            "Unexpected restart helper"
        );
        Command::new(&game)
            .current_dir(game.parent().context("Missing game folder")?)
            .spawn()?;
        return Ok(());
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
            .status()?;
        ensure!(
            status.success(),
            "Installation failed or needs an OS restart: {status}"
        );
        let updated = service::installed_game()?;
        ensure!(updated == path, "Installation folder changed");
        Command::new(updated)
            .current_dir(path.parent().context("Missing game folder")?)
            .env("BAND_RESUME_SETUP", "1")
            .spawn()?;
        Ok(())
    })();
    if result.is_err() {
        rfd::MessageDialog::new()
            .set_title("The Beatle Band")
            .set_description(crate::update_text::failure(&root))
            .set_level(rfd::MessageLevel::Error)
            .show();
    }
    result
}
