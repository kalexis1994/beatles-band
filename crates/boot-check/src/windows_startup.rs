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

// SAFETY: called once before worker creation. Both callbacks consume UTF-16
// strings synchronously and the file handle prevents replacement during load.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn band_prepare_module(
    attach: extern "C" fn(*const u16) -> bool,
    show_error: ShowError,
) -> bool {
    let result = crate::user_data::root().and_then(|root| {
        let module = match env::var_os("PS3_VFS_ROOT") {
            Some(path) => startup_image::module::verify_for(
                &root,
                ps3_disc::Edition::mounted(Path::new(&path))?,
            )?,
            None => startup_image::module::verify(&root)?,
        };
        if !attach(wide(module.path().as_os_str()).as_ptr()) {
            return Err(io::Error::other(
                "The local game module is incompatible with this engine.",
            ));
        }
        Ok(())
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
    fn finds_workspace_relative_to_the_executable() -> io::Result<()> {
        let root = Path::new(r"C:\Game Files\Beatles");
        let executable = root.join("dist").join("TheBeatleBand.exe");
        assert_eq!(workspace_for(&executable)?, root);
        assert!(workspace_for(Path::new("TheBeatleBand.exe")).is_err());
        Ok(())
    }
}
