//! Register only a locally compiled module from this workspace.
use startup_image::module;
use std::{env, fs::File, io, path::PathBuf};

fn main() -> io::Result<()> {
    let root = env::var_os("BAND_USER_ROOT")
        .map(PathBuf::from)
        .or_else(|| {
            env::var_os("LOCALAPPDATA").map(|base| PathBuf::from(base).join("The Beatle Band"))
        })
        .ok_or_else(|| io::Error::other("Missing account data directory"))?;
    let built = PathBuf::from("build/game-module").join(module::NAME);
    let cached = module::publish(&root, &mut File::open(built)?)?;
    println!("Activated local game module at {}", cached.path().display());
    Ok(())
}
