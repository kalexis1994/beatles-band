use ps3_disc::Edition;
use startup_image::executable::prepare;
use std::{env, io};

fn main() -> io::Result<()> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let [europe, usa, destination] = args.as_slice() else {
        return Err(io::Error::other(
            "Usage: startup-image <EU ELF> <US ELF> <output folder>",
        ));
    };
    prepare(europe.as_ref(), destination.as_ref(), Edition::Europe)?;
    prepare(usa.as_ref(), destination.as_ref(), Edition::UnitedStates)
}
