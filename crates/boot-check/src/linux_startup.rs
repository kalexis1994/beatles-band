//! Linux entry point for the installed Vulkan and Proton builds.
#[cfg(target_os = "linux")]
mod media;
pub mod session_log;

use crate::GameLayout;
use std::path::Path;
use std::process::Command;
#[cfg(target_os = "linux")]
use std::{env, fs, io};

/// Resolve files relative to the actual launcher, even through a Steam symlink.
/// Cancelling the first-run picker leaves the installation unchanged.
#[cfg(target_os = "linux")]
pub fn installed_game() -> io::Result<Option<Command>> {
    let launcher = env::current_exe()?;
    let dist = launcher
        .parent()
        .ok_or_else(|| io::Error::other("Missing launcher directory"))?;
    let root = dist
        .parent()
        .ok_or_else(|| io::Error::other("Missing installation root"))?;
    let options = media::Launch::parse(env::args_os().skip(1))?;
    let proton = options == media::Launch::Proton;
    let executable = dist.join(if proton {
        "The Beatles Rock Band.exe"
    } else {
        "TheBeatleBand"
    });
    if !executable.is_file() {
        return Err(io::Error::other(format!(
            "Missing executable: {}",
            executable.display()
        )));
    }
    if !proton && !dist.join("libTheBeatleBand.Game.so").is_file() {
        return Err(io::Error::other(
            "Missing libTheBeatleBand.Game.so next to TheBeatleBand",
        ));
    }
    let Some(media_root) = options.resolve(root, &crate::user_data::root()?)? else {
        return Ok(None);
    };
    let layout = GameLayout::prepare_for(&media_root, executable)?;
    let play = layout
        .storage
        .join("Cache")
        .join(if proton { "play" } else { "vulkan" });
    fs::create_dir_all(&play)?;
    let mut command = if proton {
        let prefix = layout.storage.join("Proton");
        fs::create_dir_all(&prefix)?;
        let steam = env::var_os("STEAM_COMPAT_CLIENT_INSTALL_PATH")
            .filter(|path| !path.is_empty())
            .map(std::path::PathBuf::from)
            .or_else(|| env::home_dir().map(|home| home.join(".local/share/Steam")))
            .ok_or_else(|| io::Error::other("Cannot locate Steam."))?;
        proton_command(&layout, &steam, &prefix)?
    } else {
        fs::create_dir_all(play.join("spirv"))?;
        vulkan_command(&layout)
    };
    // The Windows entry point can reopen last-run.log through Wine.
    let log_name = if proton {
        "proton-launch.log"
    } else {
        "last-run.log"
    };
    let log = fs::File::create(play.join(log_name))?;
    command.current_dir(play);
    if !proton {
        match session_log::attach(&mut command, &launcher, &log) {
            Ok(()) => return Ok(Some(command)),
            Err(error) => eprintln!("Cannot start log writer, using direct output: {error}"),
        }
    }
    command.stdout(log.try_clone()?).stderr(log);
    Ok(Some(command))
}

fn vulkan_command(layout: &GameLayout) -> Command {
    let mut game = layout.game_command();
    game.env("PS3_TITLE", "The Beatle Band")
        .env("PS3RECOMP_VK_WINDOW", "1")
        .env("PS3RECOMP_VK_GUEST_PROGRAMS", "1")
        .env("PS3RECOMP_VK_DIRECT_PRESENT", "1")
        .env(
            "PS3RECOMP_SPIRV_CACHE",
            layout.storage.join("Cache/vulkan/spirv"),
        )
        .env("PS3RECOMP_RSX_SINGLE_PRESENT", "1")
        .env("VK_DRAW_BATCH", "1")
        .env("PS3RECOMP_FULLSCREEN", "1");
    game
}

#[cfg(target_os = "linux")]
fn proton_command(layout: &GameLayout, steam: &Path, prefix: &Path) -> io::Result<Command> {
    let common = steam.join("steamapps/common");
    let runtime = common.join("SteamLinuxRuntime_4/run");
    let proton = ["Proton 11.0", "Proton - Experimental"]
        .map(|name| common.join(name).join("proton"))
        .into_iter()
        .find(|path| path.is_file())
        .ok_or_else(|| io::Error::other("Install Proton 11 or Proton Experimental in Steam."))?;
    if !runtime.is_file() {
        return Err(io::Error::other("Install Steam Linux Runtime 4 in Steam."));
    }
    if !layout
        .executable
        .with_file_name("d3dcompiler_47.dll")
        .is_file()
    {
        return Err(io::Error::other(
            "Install the x64 Windows SDK redistributable d3dcompiler_47.dll next to The Beatles Rock Band.exe.",
        ));
    }
    let mut command = compatibility_command(&layout.executable, steam, prefix, &runtime, &proton);
    // Wine exposes the host filesystem on Z:. Use the native account's
    // saves and preferences even if the compatibility prefix is recreated.
    let path = layout
        .storage
        .to_str()
        .ok_or_else(|| io::Error::other("Proton requires a UTF-8 data path"))?;
    command.env("BAND_USER_ROOT", format!("Z:{}", path.replace('/', "\\")));
    // Wine's built-in compiler rejects RWTexture2D.GetDimensions in the depth pass.
    let mut overrides = env::var_os("WINEDLLOVERRIDES").unwrap_or_default();
    if !overrides.is_empty() {
        overrides.push(";");
    }
    overrides.push("d3dcompiler_47=n,b");
    command.env("WINEDLLOVERRIDES", overrides);
    Ok(command)
}

// No ELF argument here. The desktop entry point sets up the VFS with Wine paths.
fn compatibility_command(
    exe: &Path,
    steam: &Path,
    prefix: &Path,
    runtime: &Path,
    proton: &Path,
) -> Command {
    let mut command = Command::new(runtime);
    command
        .arg("--")
        .arg(proton)
        .arg("waitforexitandrun")
        .arg(exe)
        .env("STEAM_COMPAT_CLIENT_INSTALL_PATH", steam)
        .env("STEAM_COMPAT_DATA_PATH", prefix);
    command
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsStr;

    #[test]
    fn native_launch_selects_the_windowed_vulkan_backend_and_guest_programs() {
        let layout = GameLayout {
            media: "test-media".into(),
            storage: "test-storage".into(),
            executable: "dist/TheBeatleBand".into(),
        };
        let game = vulkan_command(&layout);
        assert_eq!(game.get_args().collect::<Vec<_>>(), [OsStr::new("--disc")]);
        assert!(
            game.get_envs()
                .any(|(key, value)| key == "PS3RECOMP_SPIRV_CACHE"
                    && value == Some(layout.storage.join("Cache/vulkan/spirv").as_os_str()))
        );
        for name in [
            "PS3RECOMP_VK_WINDOW",
            "PS3RECOMP_VK_GUEST_PROGRAMS",
            "PS3RECOMP_VK_DIRECT_PRESENT",
            "VK_DRAW_BATCH",
            "PS3RECOMP_RSX_SINGLE_PRESENT",
            "PS3RECOMP_FULLSCREEN",
        ] {
            assert!(
                game.get_envs()
                    .any(|(key, value)| key == name && value == Some(OsStr::new("1")))
            );
        }
    }

    #[test]
    fn proton_preserves_spaces_and_leaves_vfs_setup_to_desktop_startup() {
        let game = compatibility_command(
            Path::new("Game Files/The Beatles Rock Band.exe"),
            Path::new("Steam"),
            Path::new("private prefix"),
            Path::new("runtime"),
            Path::new("Proton 11.0/proton"),
        );
        assert_eq!(game.get_program(), "runtime");
        assert_eq!(
            game.get_args().collect::<Vec<_>>(),
            [
                "--",
                "Proton 11.0/proton",
                "waitforexitandrun",
                "Game Files/The Beatles Rock Band.exe"
            ]
        );
        assert!(
            game.get_envs()
                .any(|(key, value)| key == "STEAM_COMPAT_DATA_PATH"
                    && value == Some(OsStr::new("private prefix")))
        );
    }
}
