//! The game data namespace follows the title ID stored on the mounted disc.
use std::{
    io::{self, Read},
    path::Path,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edition {
    Europe,
    UnitedStates,
}

impl Edition {
    pub fn title_id(self) -> &'static str {
        match self {
            Self::Europe => "BLES00532",
            Self::UnitedStates => "BLUS30282",
        }
    }

    pub fn mounted(root: &Path) -> io::Result<Self> {
        let file = std::fs::File::open(root.join("PS3_GAME/PARAM.SFO"))?;
        let mut metadata = Vec::new();
        file.take(65537).read_to_end(&mut metadata)?;
        Self::from_sfo(&metadata)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "Unsupported disc metadata"))
    }

    /// Read a single unambiguous UTF-8 TITLE_ID from a bounded PSF key table.
    pub fn from_sfo(bytes: &[u8]) -> Option<Self> {
        if bytes.len() > 65536 || bytes.get(..4)? != b"\0PSF" {
            return None;
        }
        let word = |b: &[u8]| Some(u32::from_le_bytes(b.try_into().ok()?) as usize);
        let keys = word(bytes.get(8..12)?)?;
        let values = word(bytes.get(12..16)?)?;
        let count = word(bytes.get(16..20)?)?;
        let end = count.checked_mul(16)?.checked_add(20)?;
        if end > keys {
            return None;
        }
        let names = bytes.get(keys..values)?;
        let fields = bytes.get(values..)?;
        let mut title = None;
        for row in bytes.get(20..end)?.as_chunks::<16>().0 {
            let offset = u16::from_le_bytes([row[0], row[1]]) as usize;
            if !names.get(offset..)?.starts_with(b"TITLE_ID\0") {
                continue;
            }
            if title.is_some() || row[2..4] != [4, 2] {
                return None;
            }
            let size = word(&row[4..8])?;
            if size != 10 || size > word(&row[8..12])? {
                return None;
            }
            title = Some(
                fields
                    .get(word(&row[12..16])?..)?
                    .get(..size)?
                    .strip_suffix(&[0])?,
            );
        }
        let id = title?;
        [Self::Europe, Self::UnitedStates]
            .into_iter()
            .find(|edition| edition.title_id().as_bytes() == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn supports_both_regions_and_rejects_decoys_or_truncation() {
        for edition in [Edition::Europe, Edition::UnitedStates] {
            let mut bytes = Vec::from(*b"\0PSF\x01\x01\0\0");
            for value in [36u32, 45, 1, 0x02040000, 10, 12, 0] {
                bytes.extend(value.to_le_bytes());
            }
            bytes.extend(b"TITLE_ID\0");
            bytes.extend(edition.title_id().as_bytes());
            bytes.push(0);
            assert_eq!(Edition::from_sfo(&bytes), Some(edition));
            for len in 0..bytes.len() {
                assert!(Edition::from_sfo(&bytes[..len]).is_none());
            }
            bytes[36] = b'X';
            assert!(Edition::from_sfo(&bytes).is_none());
        }
    }
}
