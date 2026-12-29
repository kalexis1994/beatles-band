use std::{env, io, path::Path};

fn main() -> io::Result<()> {
    let args = env::args_os().skip(1).collect::<Vec<_>>();
    let [disc, elf, account] = args.as_slice() else {
        return Err(io::Error::other(
            "Usage: game-module-builder <disc root> <matching ELF> <account directory>",
        ));
    };
    game_module_builder::build(
        Path::new(disc),
        Path::new(elf),
        Path::new(account),
        |stage| {
            println!("{stage:?}");
            Ok(())
        },
    )
}
