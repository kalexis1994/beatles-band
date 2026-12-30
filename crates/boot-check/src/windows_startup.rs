//! Double-click startup uses the same virtual filesystem as boot-check.
use crate::GameLayout;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::{env, fs, io};

type SetVariable = extern "C" fn(*const u16, *const u16) -> i32;
type ShowError = extern "C" fn(*const u16);

fn wide(text: &OsStr) -> Vec<u16> {
    text.encode_wide().chain([0]).collect()
}

fn workspace_for(executable: &Path) -> io::Result<&Path> {
    executable
        .parent()
        .and_then(Path::parent)
        .ok_or_else(|| io::Error::other("Place the executable in the project's dist directory."))
}

fn prepare(set_variable: SetVariable) -> io::Result<()> {
    let executable = env::current_exe()?;
    let layout = GameLayout::prepare_for(workspace_for(&executable)?, executable.clone())?;
    let play = layout.storage.join("Cache/play");
    fs::create_dir_all(&play)?;
    env::set_current_dir(play)?;

    let mut settings = layout.game_command();
    settings.env("PS3_TITLE", "The Beatle Band");
    for (name, value) in settings.get_envs() {
        if let Some(value) = value
            && set_variable(wide(name).as_ptr(), wide(value).as_ptr()) != 0
        {
            return Err(io::Error::other(format!("Could not set {name:?}")));
        }
    }
    Ok(())
}

// SAFETY: the unique export is called once before PS3Recomp starts its threads.
// The CRT copies each UTF-16 string synchronously. Neither callback retains pointers.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn band_prepare_desktop(set_variable: SetVariable, show_error: ShowError) -> bool {
    if let Err(error) = prepare(set_variable) {
        show_error(wide(OsStr::new(&error.to_string())).as_ptr());
        return false;
    }
    true
}

// A v0.2.0 module imports the original engine filename. A hard link resolves
// to the loaded image, including its live exported globals. A copy would
// create a second set of globals and break the module ABI.
fn attach_engine(executable: &Path, mut load: impl FnMut(Option<&Path>) -> u32) -> io::Result<()> {
    const ERROR_MOD_NOT_FOUND: u32 = 126;
    let mut status = load(None);
    if status == ERROR_MOD_NOT_FOUND {
        let parent = executable
            .parent()
            .ok_or_else(|| io::Error::other("Missing engine directory"))?;
        let directory = tempfile::Builder::new()
            .prefix("band-abi-")
            .tempdir_in(parent)?;
        fs::hard_link(executable, directory.path().join("TheBeatleBand.exe"))?;
        status = load(Some(directory.path()));
    }
    if status != 0 {
        return Err(io::Error::other(format!(
            "Cannot load the local game module: {}",
            io::Error::from_raw_os_error(status as i32)
        )));
    }
    Ok(())
}

fn resolve_module(
    executable: &Path,
    packaged: Option<&str>,
    account: impl FnOnce() -> io::Result<std::path::PathBuf>,
    disc: Option<&Path>,
) -> io::Result<startup_image::module::VerifiedModule> {
    use startup_image::module;
    let edition = disc.map(ps3_disc::Edition::mounted).transpose()?;
    if let Some(digest) = packaged {
        let directory = executable
            .parent()
            .ok_or_else(|| io::Error::other("Missing engine directory"))?;
        return module::verify_packaged(directory, digest).map_err(|error| {
            io::Error::new(
                error.kind(),
                format!("Repair The Beatle Band installation. {error}"),
            )
        });
    }
    let root = account()?;
    match edition {
        Some(edition) => module::verify_for(&root, edition),
        None => module::verify(&root),
    }
}

// SAFETY: called once before worker creation. Both callbacks consume UTF-16
// strings synchronously and the file handle prevents replacement during load.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn band_prepare_module(
    attach: extern "C" fn(*const u16, *const u16) -> u32,
    show_error: ShowError,
) -> bool {
    let result = env::current_exe().and_then(|executable| {
        let module = resolve_module(
            &executable,
            startup_image::module::packaged_digest(),
            crate::user_data::root,
            env::var_os("PS3_VFS_ROOT").as_deref().map(Path::new),
        )?;
        let path = wide(module.path().as_os_str());
        attach_engine(&executable, |directory| {
            let search = directory.map(|dir| wide(dir.as_os_str()));
            attach(
                path.as_ptr(),
                search.as_ref().map_or(std::ptr::null(), |s| s.as_ptr()),
            )
        })
    });
    if let Err(error) = result {
        show_error(wide(OsStr::new(&error.to_string())).as_ptr());
        return false;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn damaged_package_never_falls_back_to_an_old_local_module() -> io::Result<()> {
        use startup_image::module;
        let home = tempfile::tempdir()?;
        let game = home.path().join("The Beatles Rock Band.exe");
        let local = module::publish(home.path(), &mut &b"legacy"[..])?;
        let account = || Ok(home.path().to_owned());
        assert_eq!(
            resolve_module(&game, None, account, None)?.path(),
            local.path()
        );
        assert!(resolve_module(&game, Some("bad"), account, None).is_err());
        fs::write(home.path().join(module::NAME), b"other")?;
        assert!(resolve_module(&game, Some("bad"), account, None).is_err());
        Ok(())
    }

    #[test]
    fn only_missing_imports_use_a_temporary_link_to_the_same_file() -> io::Result<()> {
        let folder = tempfile::tempdir()?;
        let game = folder.path().join("The Beatles Rock Band.exe");
        fs::write(&game, b"initial")?;
        let mut calls = 0;
        attach_engine(&game, |directory| {
            calls += 1;
            let Some(dir) = directory else { return 126 };
            assert!(fs::write(dir.join("TheBeatleBand.exe"), b"shared").is_ok());
            0
        })?;
        assert_eq!(calls, 2);
        assert_eq!(fs::read(&game)?, b"shared");
        for status in [0, 11] {
            let result = attach_engine(&game, |dir| {
                assert!(dir.is_none());
                status
            });
            assert_eq!(result.is_ok(), status == 0);
        }
        assert!(attach_engine(&game, |_| 126).is_err());
        assert_eq!(folder.path().read_dir()?.count(), 1);
        Ok(())
    }

    #[test]
    fn finds_workspace_relative_to_the_executable() -> io::Result<()> {
        let root = Path::new(r"C:\Game Files\Beatles");
        let executable = root.join("dist").join("The Beatles Rock Band.exe");
        assert_eq!(workspace_for(&executable)?, root);
        assert!(workspace_for(Path::new("The Beatles Rock Band.exe")).is_err());
        Ok(())
    }
}
