//! S3SP v1 stores little-endian family/variant records and two big-endian
//! CGB objects per variant. Discard an entire invalid candidate before use.
use std::collections::HashSet;

pub(super) const SIGNATURE: &[u8] = b"S3SP\x01\0\0\0";
pub(super) const MAX_VARIANTS: usize = 32_768;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub(super) enum Program<'a> {
    Vertex(&'a [u8]),
    Pixel { code: &'a [u8], control: u16 },
}

pub(super) struct Material<'a> {
    pub family: &'a str,
    pub variation: u64,
    pub vertex: Program<'a>,
    pub pixel: Program<'a>,
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, length: usize) -> Option<&'a [u8]> {
        let (field, rest) = self.0.split_at_checked(length)?;
        self.0 = rest;
        Some(field)
    }

    fn length(&mut self) -> Option<usize> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?) as usize)
    }

    fn program(&mut self, stage: u8) -> Option<Program<'a>> {
        let size = self.length()?;
        let record = self.take(size)?;
        let header = record.get(..32)?;
        if &header[..8] != b"CGB\0\0\0\0\0" || header[10..12] != [stage, 3] {
            return None;
        }
        let bytes = u16::from_be_bytes([header[8], header[9]]) as usize;
        if bytes == 0 || !bytes.is_multiple_of(16) {
            return None;
        }
        let code = record.get(32..32 + bytes)?;
        match stage {
            0 if bytes <= 512 * 16 => Some(Program::Vertex(code)),
            1 => Some(Program::Pixel {
                code,
                control: u16::from_be_bytes([header[26], header[27]]),
            }),
            _ => None,
        }
    }
}

pub(super) fn parse(bytes: &[u8]) -> Option<Vec<Material<'_>>> {
    let mut reader = Reader(bytes.strip_prefix(SIGNATURE)?);
    let families = reader.length()?;
    if !(1..=256).contains(&families) {
        return None;
    }
    let mut names = HashSet::new();
    let mut variants = Vec::new();
    for _ in 0..families {
        let length = reader.length()?;
        if !(1..=128).contains(&length) {
            return None;
        }
        let family = std::str::from_utf8(reader.take(length)?).ok()?;
        if !family
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
            || !names.insert(family)
        {
            return None;
        }
        let count = reader.length()?;
        if count > MAX_VARIANTS - variants.len() {
            return None;
        }
        for _ in 0..count {
            variants.push(Material {
                family,
                variation: u64::from_le_bytes(reader.take(8)?.try_into().ok()?),
                vertex: reader.program(0)?,
                pixel: reader.program(1)?,
            });
        }
    }
    (!variants.is_empty()).then_some(variants)
}
