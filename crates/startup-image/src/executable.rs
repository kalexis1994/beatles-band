//! Offline preparation. Only the two reviewed, byte-identical builds qualify.
use crate::{BASE, END, READ_ONLY, WRITABLE};
use ps3_disc::Edition;
use sha2::{Digest, Sha256};
use std::{fs, io, path::Path};

use crate::switch_tables;

/// A byte-exact input keeps generated code and regional hooks in sync.
pub fn read_verified(source: &Path, edition: Edition) -> io::Result<Vec<u8>> {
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
    Ok(bytes)
}

pub fn prepare(source: &Path, destination: &Path, edition: Edition) -> io::Result<()> {
    let bytes = read_verified(source, edition)?;
    prepare_tables(&bytes, destination, edition)
}

fn prepare_tables(bytes: &[u8], destination: &Path, edition: Edition) -> io::Result<()> {
    let mut packed = edition.title_id().as_bytes().to_vec();
    for section in [READ_ONLY, WRITABLE] {
        packed.extend_from_slice(&bytes[section.start - BASE..section.end - BASE]);
    }
    let tables = switch_tables::collect(bytes, WRITABLE);
    for range in &tables {
        packed.extend((range.start as u32).to_be_bytes());
        packed.extend((range.len() as u32).to_be_bytes());
        packed.extend_from_slice(&bytes[range.start - BASE..range.end - BASE]);
    }
    let mut memory = vec![0; END - BASE];
    crate::initialize(&mut memory, &packed, edition)
        .ok_or_else(|| io::Error::other("Invalid initial memory image"))?;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_truncation_and_same_size_substitution_before_translation() -> io::Result<()> {
        let file = tempfile::NamedTempFile::new()?;
        assert!(read_verified(file.path(), Edition::Europe).is_err());
        file.as_file().set_len(12_259_200)?;
        assert!(read_verified(file.path(), Edition::UnitedStates).is_err());
        Ok(())
    }
}
