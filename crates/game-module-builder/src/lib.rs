//! First-party orchestration for compiling one verified, readable edition.
//! The private inputs and all generated sources stay on the player's machine.
use ps3_disc::Edition;
use startup_image::{executable, module};
use std::{fs, io, path::Path};

mod compiler;
pub use compiler::check_tools;

const KIT: &[(&str, &[u8])] = include!(concat!(env!("OUT_DIR"), "/inventory.rs"));

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Stage {
    Prepare,
    Analyze,
    TranslatePpu,
    TranslateSpu,
    Compile,
    Activate,
}

pub fn available() -> bool {
    !KIT.is_empty()
}

pub fn build(
    disc: &Path,
    elf: &Path,
    account: &Path,
    mut progress: impl FnMut(Stage) -> io::Result<()>,
) -> io::Result<()> {
    if !available() {
        return Err(io::Error::other("This build has no compilation kit"));
    }
    if !account.is_absolute() || !disc.is_absolute() || !elf.is_absolute() {
        return Err(io::Error::other("Expected absolute module build paths"));
    }
    let edition = Edition::mounted(disc)?;
    let archive = disc.join("PS3_GAME/USRDIR/gen/main_ps3_2.ark");
    progress(Stage::Prepare)?;
    let input = executable::read_verified(elf, edition)?;
    let cache = account.join("Cache/Build");
    fs::create_dir_all(&cache)?;
    let workspace = tempfile::Builder::new().prefix("bb-").tempdir_in(&cache)?;
    let root = workspace.path();
    for (path, bytes) in KIT {
        let destination = root.join(path);
        fs::create_dir_all(
            destination
                .parent()
                .ok_or_else(|| io::Error::other("Invalid build source"))?,
        )?;
        fs::write(destination, bytes)?;
    }
    let source = root.join("EBOOT.ELF");
    fs::write(&source, input)?;
    executable::prepare(&source, &root.join("build/startup"), edition)?;
    let log = cache.join(format!("{}.log", edition.title_id()));
    compiler::translate(root, edition, &archive, &log, &mut progress)?;
    let library = root.join("build/game-module").join(module::NAME);
    progress(Stage::Activate)?;
    module::publish_for(account, edition, &mut fs::File::open(library)?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn inventory_contains_only_public_sources() {
        let names = include_str!("../kit.txt").lines().collect::<Vec<_>>();
        assert!(names.contains(&"references/ps3recomp/LICENSE"));
        for name in names {
            assert!(
                name.starts_with("tools/")
                    || name.starts_with("native/")
                    || name.starts_with("references/ps3recomp/")
            );
            assert!(!name.contains(".."));
            assert!(
                name.ends_with("/LICENSE")
                    || matches!(
                        Path::new(name).extension().and_then(|e| e.to_str()),
                        Some("txt" | "cmake" | "def" | "h" | "c" | "cpp" | "cmd" | "py" | "json")
                    )
            );
        }
    }
}
