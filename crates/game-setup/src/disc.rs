//! The port uses one runtime with two regional disc manifests. File hashes let
//! repacked images use different sector layouts without accepting changed assets.
use crate::iso9660::Index;
use ps3_disc::Edition;
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{self, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
};

#[derive(Clone, Copy)]
pub(super) struct Asset {
    pub path: &'static str,
    pub length: u64,
    pub digest: &'static str,
}

pub(super) const ELF_NAME: &str = "EBOOT.ELF";

pub(super) fn executable(edition: Edition) -> Asset {
    Asset {
        path: ELF_NAME,
        length: 12_259_200,
        digest: match edition {
            Edition::Europe => "7cc6ecaa7a3c4cf607e4e47c54b36651639c928a39c1390754cc1f05f6fddcbf",
            Edition::UnitedStates => {
                "f9e9a227f7885816fa28304b6edcf65f14d75ff413917a0be7ae2448ff1e9d72"
            }
        },
    }
}

pub(super) fn assets(edition: Edition) -> io::Result<Vec<Asset>> {
    match edition {
        Edition::Europe => include_str!("../bles00532.sha256"),
        Edition::UnitedStates => include_str!("../blus30282.sha256"),
    }
    .lines()
    .map(|line| {
        let invalid = || io::Error::other("Invalid build manifest");
        let mut fields = line.split_whitespace();
        let digest = fields.next().ok_or_else(invalid)?;
        let length = fields
            .next()
            .and_then(|n| n.parse().ok())
            .ok_or_else(invalid)?;
        let path = fields.next().ok_or_else(invalid)?;
        Ok(Asset {
            path,
            length,
            digest,
        })
    })
    .collect()
}

enum Source {
    Image { file: File, index: Index },
    Directory(PathBuf),
}

pub struct Disc {
    pub edition: Edition,
    source: Source,
    pub(super) files: Vec<Asset>,
}

impl Disc {
    /// Accept the original image, the extraction root or its PARAM.SFO.
    pub fn open(path: &Path) -> io::Result<Self> {
        let source = if path.is_dir() {
            Source::Directory(path.to_owned())
        } else if path
            .file_name()
            .is_some_and(|n| n.eq_ignore_ascii_case("PARAM.SFO"))
        {
            let root = path
                .parent()
                .filter(|p| {
                    p.file_name()
                        .is_some_and(|n| n.eq_ignore_ascii_case("PS3_GAME"))
                })
                .and_then(Path::parent)
                .ok_or_else(|| io::Error::other("Select PS3_GAME/PARAM.SFO"))?;
            Source::Directory(root.to_owned())
        } else {
            let mut file = File::open(path)?;
            let index = Index::open(&mut file)?;
            Source::Image { file, index }
        };
        let mut disc = Self {
            source,
            edition: Edition::Europe,
            files: Vec::new(),
        };
        let metadata = assets(Edition::Europe)?
            .into_iter()
            .find(|f| f.path == "PS3_GAME/PARAM.SFO")
            .ok_or_else(|| io::Error::other("Missing metadata manifest"))?;
        let mut bytes = Vec::new();
        disc.reader(metadata)?.read_to_end(&mut bytes)?;
        disc.edition = Edition::from_sfo(&bytes)
            .ok_or_else(|| io::Error::other("Unsupported game or region"))?;
        disc.files = assets(disc.edition)?;
        // Check the selected region's metadata and archive header before showing
        // the confirmation page. Hash the large archives once, during transfer.
        let mut scratch = vec![0; 256 * 1024];
        for i in 0..disc.files.len() {
            let asset = disc.files[i];
            let mut file = disc.reader(asset)?;
            if matches!(
                asset.path,
                "PS3_GAME/PARAM.SFO" | "PS3_GAME/USRDIR/gen/main_ps3.hdr"
            ) {
                transfer(asset, &mut file, &mut io::sink(), &mut scratch, &mut |_| {
                    Ok(())
                })?;
            }
        }
        Ok(disc)
    }

    pub(super) fn reader(&mut self, asset: Asset) -> io::Result<io::Take<File>> {
        let (file, length) = match &mut self.source {
            Source::Directory(root) => {
                let file = File::open(root.join(asset.path))?;
                let length = file.metadata()?.len();
                (file, length)
            }
            Source::Image { file, index } => {
                let extent = index.file(file, asset.path)?;
                file.seek(SeekFrom::Start(extent.offset))?;
                (file.try_clone()?, extent.length)
            }
        };
        if length != asset.length {
            return Err(mismatch(asset));
        }
        Ok(file.take(length))
    }
}

fn mismatch(asset: Asset) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        format!("{} does not match the supported build", asset.path),
    )
}

pub(super) fn transfer(
    asset: Asset,
    reader: &mut impl Read,
    writer: &mut impl io::Write,
    scratch: &mut [u8],
    progress: &mut impl FnMut(usize) -> io::Result<()>,
) -> io::Result<()> {
    let mut hash = Sha256::new();
    let mut copied = 0;
    loop {
        let n = reader.read(scratch)?;
        if n == 0 {
            break;
        }
        copied += n as u64;
        if copied > asset.length {
            return Err(mismatch(asset));
        }
        hash.update(&scratch[..n]);
        writer.write_all(&scratch[..n])?;
        progress(n)?;
    }
    if copied != asset.length || format!("{:x}", hash.finalize()) != asset.digest {
        return Err(mismatch(asset));
    }
    Ok(())
}

/// The encrypted EBOOT.BIN on the disc cannot replace the user's readable ELF.
pub fn verify_executable(edition: Edition, path: &Path) -> io::Result<()> {
    let expected = executable(edition);
    let mut file = File::open(path)?;
    if file.metadata()?.len() != expected.length {
        return Err(mismatch(expected));
    }
    transfer(
        expected,
        &mut file,
        &mut io::sink(),
        &mut vec![0; 256 * 1024],
        &mut |_| Ok(()),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn equal_length_regional_executables_have_distinct_identities() {
        let europe = executable(Edition::Europe);
        let usa = executable(Edition::UnitedStates);
        assert_eq!(usa.length, europe.length);
        assert_ne!(usa.digest, europe.digest);
        assert_eq!(usa.path, europe.path);
    }
    #[test]
    fn inventory_has_unique_relative_files_and_all_archives() -> io::Result<()> {
        let list = assets(Edition::Europe)?;
        let usa = assets(Edition::UnitedStates)?;
        assert!(usa.iter().map(|a| a.path).eq(list.iter().map(|a| a.path)));
        assert_ne!(Edition::Europe.title_id(), Edition::UnitedStates.title_id());
        assert_eq!(
            usa.iter()
                .zip(&list)
                .filter(|(a, b)| a.digest != b.digest)
                .count(),
            8
        );
        let names: std::collections::HashSet<_> = list.iter().map(|a| a.path).collect();
        assert_eq!(names.len(), 21);
        for asset in &list {
            assert!(
                Path::new(asset.path)
                    .components()
                    .all(|c| matches!(c, std::path::Component::Normal(_)))
            );
            assert_eq!(asset.digest.len(), 64);
        }
        for i in 0..10 {
            assert!(names.contains(format!("PS3_GAME/USRDIR/gen/main_ps3_{i}.ark").as_str()));
        }
        Ok(())
    }
    #[test]
    fn rejects_equal_size_substitution_and_truncation() {
        let asset = Asset {
            path: "test",
            length: 3,
            digest: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        };
        for input in ["abc", "xyz", "ab", "abcd"] {
            assert_eq!(
                transfer(
                    asset,
                    &mut input.as_bytes(),
                    &mut io::sink(),
                    &mut [0; 2],
                    &mut |_| Ok(())
                )
                .is_ok(),
                input == "abc"
            );
        }
    }
}
