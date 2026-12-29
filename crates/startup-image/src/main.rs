//! Offline preparation. Only the two reviewed, byte-identical builds qualify.
use ps3_disc::Edition;
use sha2::{Digest, Sha256};
use startup_image::{BASE, END, READ_ONLY, WRITABLE};
use std::{env, fs, io, path::Path};

mod switch_tables;

fn prepare(source: &Path, destination: &Path, edition: Edition) -> io::Result<()> {
    let expected = match edition {
        Edition::Europe => "7cc6ecaa7a3c4cf607e4e47c54b36651639c928a39c1390754cc1f05f6fddcbf",
        Edition::UnitedStates => "f9e9a227f7885816fa28304b6edcf65f14d75ff413917a0be7ae2448ff1e9d72",
    };
    let invalid = || {
        io::Error::other(format!(
            "Unsupported build input for {}",
            edition.title_id()
        ))
    };
    let mut file = fs::File::open(source)?;
    let mut bytes = vec![0; 12_259_200];
    if file.metadata()?.len() != bytes.len() as u64 {
        return Err(invalid());
    }
    io::Read::read_exact(&mut file, &mut bytes)?;
    if format!("{:x}", Sha256::digest(&bytes)) != expected {
        return Err(invalid());
    }
    let mut packed = edition.title_id().as_bytes().to_vec();
    for section in [READ_ONLY, WRITABLE] {
        packed.extend_from_slice(&bytes[section.start - BASE..section.end - BASE]);
    }
    let tables = switch_tables::collect(&bytes, WRITABLE);
    for range in &tables {
        packed.extend((range.start as u32).to_be_bytes());
        packed.extend((range.len() as u32).to_be_bytes());
        packed.extend_from_slice(&bytes[range.start - BASE..range.end - BASE]);
    }
    let mut memory = vec![0; END - BASE];
    startup_image::initialize(&mut memory, &packed, edition).ok_or_else(invalid)?;
    fs::create_dir_all(destination)?;
    fs::write(
        destination.join(format!("{}.startup", edition.title_id())),
        &packed,
    )?;
    println!(
        "{}: {} switch tables, {} bytes, SHA-256 {:x}",
        edition.title_id(),
        tables.len(),
        packed.len(),
        Sha256::digest(&packed)
    );
    Ok(())
}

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
