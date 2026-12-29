//! Only the explicit public source inventory may enter the installer.
use std::{
    env, fs,
    io::{self, Write},
    path::PathBuf,
};

fn main() -> io::Result<()> {
    println!("cargo:rerun-if-env-changed=BAND_EMBED_MODULE_KIT");
    println!("cargo:rerun-if-changed=kit.txt");
    let out = PathBuf::from(
        env::var_os("OUT_DIR").ok_or_else(|| io::Error::other("Missing Cargo output directory"))?,
    );
    let mut index = fs::File::create(out.join("inventory.rs"))?;
    writeln!(index, "&[")?;
    if env::var_os("BAND_EMBED_MODULE_KIT").as_deref() == Some("1".as_ref()) {
        for name in include_str!("kit.txt").lines() {
            let source = format!("../../{name}");
            println!("cargo:rerun-if-changed={source}");
            let file = fs::canonicalize(&source)
                .map_err(|error| io::Error::other(format!("{name}: {error}")))?;
            writeln!(index, "({name:?}, include_bytes!({file:?}).as_slice()),")?;
        }
    }
    writeln!(index, "]")
}
