//! Exercise the actual package recipe without any disc, SDK or translated code.
#![cfg(all(target_os = "linux", target_arch = "x86_64"))]
#![forbid(unsafe_code)]

use std::{env, fs, io, path::Path, process::Command};

fn package(root: &Path, runtime: &Path) -> Command {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../installer/linux/package.cmake");
    let mut command = Command::new("cmake");
    command
        .current_dir(root)
        .arg(format!(
            "-DDIST={}",
            root.join("Test Distribution").display()
        ))
        .arg(format!("-DRUNTIME={}", runtime.display()))
        .arg("-DSDK_LICENSE=notice.txt")
        .arg("-DSDL_NOTICE=notice.txt")
        .arg("-P")
        .arg(script);
    command
}

#[test]
#[ignore = "requires the pinned BAND_APPIMAGE_RUNTIME and Linux packaging tools"]
fn relocatable_package_excludes_private_files_and_preserves_the_previous_build() -> io::Result<()> {
    let runtime = env::var_os("BAND_APPIMAGE_RUNTIME")
        .ok_or_else(|| io::Error::other("Set BAND_APPIMAGE_RUNTIME to the pinned runtime"))?;
    let runtime = Path::new(&runtime).canonicalize()?;
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    let dist = root.join("Test Distribution");
    fs::create_dir(&dist)?;
    fs::write(root.join("notice.txt"), b"Test only")?;
    fs::copy(
        env!("CARGO_BIN_EXE_the-beatle-band-launcher"),
        dist.join("the-beatle-band-launcher"),
    )?;
    // Echo makes the argument passed to the game observable in the session log.
    fs::copy("/bin/echo", dist.join("TheBeatleBand"))?;
    let module = dist.join("libTheBeatleBand.Game.so");
    fs::copy("/bin/true", &module)?;
    fs::write(dist.join("private.iso"), b"must stay outside")?;
    let build = package(root, &runtime).output()?;
    assert!(
        build.status.success(),
        "{}",
        String::from_utf8_lossy(&build.stderr)
    );

    let image = dist.join("TheBeatleBand-x86_64.AppImage");
    let contents = fs::read(&image)?;
    fs::write(&module, b"wrong architecture")?;
    assert!(!package(root, &runtime).output()?.status.success());
    assert_eq!(fs::read(&image)?, contents);

    let moved = root.join("Moved game.AppImage");
    fs::rename(&image, &moved)?;
    let extract = Command::new(&moved)
        .current_dir(root)
        .arg("--appimage-extract")
        .output()?;
    assert!(
        extract.status.success(),
        "{}",
        String::from_utf8_lossy(&extract.stderr)
    );
    let app = root.join("squashfs-root");
    assert_eq!(
        fs::read_link(app.join("AppRun"))?,
        Path::new("usr/bin/the-beatle-band-launcher")
    );
    assert_eq!(fs::read_dir(app.join("usr/bin"))?.count(), 4);
    assert!(!app.join("usr/bin/private.iso").exists());

    let account = root.join("Private profile");
    let disc = account.join("Media/local/bles00532/disc/PS3_GAME");
    let archives = disc.join("USRDIR/gen");
    fs::create_dir_all(&archives)?;
    fs::write(disc.join("PARAM.SFO"), [])?;
    fs::write(archives.join("main_ps3.hdr"), [])?;
    for index in 0..10 {
        fs::write(archives.join(format!("main_ps3_{index}.ark")), [])?;
    }
    let run = Command::new(moved)
        .arg("--appimage-extract-and-run")
        .env("BAND_USER_ROOT", &account)
        .current_dir(root)
        .output()?;
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert_eq!(
        fs::read_to_string(account.join("Cache/vulkan/last-run.log"))?,
        "--disc\n"
    );
    Ok(())
}
