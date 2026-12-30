#![cfg(target_os = "linux")]
#![forbid(unsafe_code)]

use std::{
    fs, io,
    os::unix::fs::PermissionsExt,
    path::Path,
    process::Command,
    time::{Duration, Instant},
};

#[test]
fn steam_pid_and_merged_diagnostics_survive_exec() -> io::Result<()> {
    let root = std::env::temp_dir().join(format!("band-launcher-test-{}", std::process::id()));
    fs::create_dir(&root)?;
    let result = exercise_launcher(&root);
    fs::remove_dir_all(root)?;
    result
}

fn exercise_launcher(root: &Path) -> io::Result<()> {
    let archive = root.join("local/bles00532/disc/PS3_GAME/USRDIR/gen");
    fs::create_dir_all(&archive)?;
    fs::write(root.join("local/bles00532/disc/PS3_GAME/PARAM.SFO"), [])?;
    fs::write(archive.join("main_ps3.hdr"), [])?;
    for index in 0..10 {
        fs::write(archive.join(format!("main_ps3_{index}.ark")), [])?;
    }

    let dist = root.join("dist");
    fs::create_dir(&dist)?;
    let launcher = dist.join("the-beatle-band-launcher");
    fs::copy(env!("CARGO_BIN_EXE_the-beatle-band-launcher"), &launcher)?;
    fs::write(dist.join("libTheBeatleBand.Game.so"), [])?;
    let game = dist.join("TheBeatleBand");
    fs::write(
        &game,
        b"#!/bin/sh\n[ \"$*\" = --disc ] || exit 1\necho $$\nprintf tail >&2\nexit 17\n",
    )?;
    fs::set_permissions(&game, fs::Permissions::from_mode(0o755))?;

    let mut process = Command::new(launcher)
        .env("XDG_DATA_HOME", root.join("user"))
        .env_remove("BAND_USER_ROOT")
        .spawn()?;
    let expected = format!("{}\ntail", process.id());
    let status = process.wait()?;
    let log = root.join("user/the-beatle-band/Cache/vulkan/last-run.log");
    let start = Instant::now();
    while fs::read_to_string(&log)? != expected {
        if start.elapsed() > Duration::from_secs(5) {
            return Err(io::Error::other(
                "Session writer did not drain both streams",
            ));
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(status.code(), Some(17));
    Ok(())
}
