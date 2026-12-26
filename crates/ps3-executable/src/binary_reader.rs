use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum HeaderError {
    #[error("Expected a PS3 SELF container")]
    InvalidSelfMagic,
    #[error("Expected a big-endian PowerPC64 ELF")]
    UnsupportedArchitecture,
    #[error("Invalid or truncated {0}")]
    InvalidRange(&'static str),
    #[error("Unsupported {0} record size")]
    InvalidRecordSize(&'static str),
}

/// Addresses in a SELF header are 64-bit file offsets, even on narrower hosts.
pub(crate) fn read_table<'a>(
    executable: &'a [u8],
    offset: u64,
    byte_count: usize,
    name: &'static str,
) -> Result<&'a [u8], HeaderError> {
    let start = usize::try_from(offset).map_err(|_| HeaderError::InvalidRange(name))?;
    executable
        .get(start..)
        .and_then(|tail| tail.get(..byte_count))
        .ok_or(HeaderError::InvalidRange(name))
}

pub(crate) fn field<const WIDTH: usize>(
    record: &[u8],
    offset: usize,
) -> Result<[u8; WIDTH], HeaderError> {
    record
        .get(offset..)
        .and_then(|tail| tail.first_chunk::<WIDTH>())
        .copied()
        .ok_or(HeaderError::InvalidRange("header field"))
}

pub(crate) fn read_u16(record: &[u8], offset: usize) -> Result<u16, HeaderError> {
    Ok(u16::from_be_bytes(field(record, offset)?))
}

pub(crate) fn read_u32(record: &[u8], offset: usize) -> Result<u32, HeaderError> {
    Ok(u32::from_be_bytes(field(record, offset)?))
}

pub(crate) fn read_u64(record: &[u8], offset: usize) -> Result<u64, HeaderError> {
    Ok(u64::from_be_bytes(field(record, offset)?))
}
