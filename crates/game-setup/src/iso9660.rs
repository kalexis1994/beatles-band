//! Read only the primary ISO 9660 tree. The hybrid disc also has a UDF view.
//! Names supplied by the disc are never used as output paths.
use std::{
    collections::BTreeMap,
    io::{self, Read, Seek, SeekFrom},
};

const SECTOR: usize = 2048;
const DIRECTORY_LIMIT: u64 = 1 << 20;

#[derive(Clone, Copy)]
pub(super) struct Extent {
    pub offset: u64,
    pub length: u64,
    directory: bool,
}

fn invalid() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "Invalid or incomplete ISO 9660 image",
    )
}

fn both_endian(bytes: &[u8]) -> io::Result<u64> {
    let little = u32::from_le_bytes(bytes[..4].try_into().map_err(|_| invalid())?);
    let big = u32::from_be_bytes(bytes[4..8].try_into().map_err(|_| invalid())?);
    if big != little {
        return Err(invalid());
    }
    Ok(u64::from(little))
}

impl Extent {
    fn read(record: &[u8], limit: u64) -> io::Result<Self> {
        if record.len() < 34 || record[1] != 0 || record[26..28] != [0, 0] {
            return Err(invalid());
        }
        let offset = both_endian(&record[2..10])? * SECTOR as u64;
        let length = both_endian(&record[10..18])?;
        if offset + length > limit {
            return Err(invalid());
        }
        Ok(Self {
            offset,
            length,
            directory: record[25] & 2 != 0,
        })
    }
}

pub(super) struct Index {
    root: Extent,
    volume: u64,
    directories: BTreeMap<u64, BTreeMap<String, Extent>>,
}

impl Index {
    pub fn open(reader: &mut (impl Read + Seek)) -> io::Result<Self> {
        let length = reader.seek(SeekFrom::End(0))?;
        reader.seek(SeekFrom::Start(16 * SECTOR as u64))?;
        let mut sector = [0; SECTOR];
        for _ in 0..32 {
            reader.read_exact(&mut sector)?;
            if &sector[1..7] != b"CD001\x01" || sector[0] == 255 {
                break;
            }
            if sector[0] != 1 {
                continue;
            }
            if sector[128..132] != [0, 8, 8, 0] || sector[156] != 34 {
                return Err(invalid());
            }
            let volume = both_endian(&sector[80..88])? * SECTOR as u64;
            if volume > length {
                return Err(invalid());
            }
            let root = Extent::read(&sector[156..190], volume)?;
            return Ok(Self {
                root,
                volume,
                directories: BTreeMap::new(),
            });
        }
        Err(invalid())
    }

    pub fn file(&mut self, reader: &mut (impl Read + Seek), path: &str) -> io::Result<Extent> {
        let mut current = self.root;
        for name in path.split('/') {
            if !current.directory || !(1..=DIRECTORY_LIMIT).contains(&current.length) {
                return Err(invalid());
            }
            if let std::collections::btree_map::Entry::Vacant(slot) =
                self.directories.entry(current.offset)
            {
                reader.seek(SeekFrom::Start(current.offset))?;
                let mut bytes = vec![0; current.length as usize];
                reader.read_exact(&mut bytes)?;
                slot.insert(entries(&bytes, self.volume)?);
            }
            current = *self.directories[&current.offset]
                .get(&name.to_ascii_uppercase())
                .ok_or_else(|| {
                    io::Error::new(io::ErrorKind::NotFound, format!("Missing disc file {path}"))
                })?;
        }
        if current.directory {
            return Err(invalid());
        }
        Ok(current)
    }
}

fn entries(bytes: &[u8], limit: u64) -> io::Result<BTreeMap<String, Extent>> {
    let mut result = BTreeMap::new();
    let mut pending: Option<(String, Extent)> = None;
    for mut sector in bytes.chunks(SECTOR) {
        while let Some(&size) = sector.first().filter(|&&n| n != 0) {
            let (record, rest) = sector
                .split_at_checked(usize::from(size))
                .ok_or_else(invalid)?;
            sector = rest;
            let mut extent = Extent::read(record, limit)?;
            let raw = record
                .get(33..33 + usize::from(record[32]))
                .ok_or_else(invalid)?;
            if raw == [0] || raw == [1] {
                continue;
            }
            let name = std::str::from_utf8(raw).map_err(|_| invalid())?;
            let name = name.strip_suffix(";1").unwrap_or(name).to_ascii_uppercase();
            if let Some((previous, first)) = pending.take() {
                if previous != name
                    || extent.directory
                    || first.offset + first.length != extent.offset
                {
                    return Err(invalid());
                }
                extent.offset = first.offset;
                extent.length += first.length;
            }
            if record[25] & 0x80 != 0 {
                if extent.directory || !extent.length.is_multiple_of(SECTOR as u64) {
                    return Err(invalid());
                }
                pending = Some((name, extent));
            } else if result.insert(name, extent).is_some() {
                return Err(invalid());
            }
        }
    }
    if pending.is_some() {
        return Err(invalid());
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    fn number(n: u32) -> [u8; 8] {
        let mut both = [0; 8];
        both[..4].copy_from_slice(&n.to_le_bytes());
        both[4..].copy_from_slice(&n.to_be_bytes());
        both
    }
    fn fixture() -> Vec<u8> {
        let mut image = vec![0; 19 * SECTOR];
        let pvd = &mut image[16 * SECTOR..];
        pvd[..7].copy_from_slice(b"\x01CD001\x01");
        pvd[80..88].copy_from_slice(&number(19));
        pvd[128..132].copy_from_slice(&[0, 8, 8, 0]);
        pvd[156] = 34;
        pvd[158..166].copy_from_slice(&number(17));
        pvd[166..174].copy_from_slice(&number(2048));
        pvd[181] = 2;
        let file = &mut image[17 * SECTOR..];
        file[0] = 44;
        file[2..10].copy_from_slice(&number(18));
        file[10..18].copy_from_slice(&number(12));
        file[32] = 11;
        file[33..44].copy_from_slice(b"PARAM.SFO;1");
        image
    }
    #[test]
    fn named_file_has_checked_sector_and_size() -> io::Result<()> {
        let mut reader = Cursor::new(fixture());
        let mut index = Index::open(&mut reader)?;
        let file = index.file(&mut reader, "param.sfo")?;
        assert_eq!((file.offset, file.length), (36864, 12));
        assert!(index.file(&mut reader, "other").is_err());
        Ok(())
    }
    #[test]
    fn consecutive_sections_form_one_archive_only_if_contiguous() -> io::Result<()> {
        let mut records = fixture()[17 * SECTOR..18 * SECTOR].to_vec();
        records.copy_within(0..44, 44);
        records[25] = 128;
        records[10..18].copy_from_slice(&number(2048));
        assert!(entries(&records, 20 * 2048).is_err());
        records[46..54].copy_from_slice(&number(19));
        assert_eq!(entries(&records, 20 * 2048)?["PARAM.SFO"].length, 2060);
        Ok(())
    }

    #[test]
    fn rejects_short_images_invalid_records_and_ambiguous_extent_sizes() {
        let original = fixture();
        assert!(Index::open(&mut Cursor::new(&original[..original.len() - 1])).is_err());
        for (offset, value) in [(0, 12), (2, 99), (10, 1), (25, 128), (32, 99)] {
            let mut bytes = original.clone();
            bytes[17 * SECTOR + offset] = value;
            let mut reader = Cursor::new(bytes);
            assert!(
                Index::open(&mut reader)
                    .and_then(|mut i| i.file(&mut reader, "PARAM.SFO"))
                    .is_err()
            );
        }
    }
}
