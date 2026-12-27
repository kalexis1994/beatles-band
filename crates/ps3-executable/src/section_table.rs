use crate::binary_reader::{HeaderError, read_table, read_u32, read_u64};

pub(crate) const SECTION_HEADER_BYTES: usize = 64;
const SHT_PROGBITS: u32 = 1;

#[derive(Debug, PartialEq, Eq)]
pub struct EntrySection {
    pub index: usize,
    pub virtual_address: u64,
    pub size_bytes: u64,
    pub flags: u64,
    pub entry_offset_bytes: u64,
}

pub(crate) fn find_entry_section(
    executable: &[u8],
    table_offset: u64,
    count: u16,
    entry_address: u64,
) -> Result<Option<EntrySection>, HeaderError> {
    if count == 0 {
        return Ok(None);
    }
    if table_offset == 0 {
        return Err(HeaderError::InvalidRange("section table"));
    }
    let table = read_table(
        executable,
        table_offset,
        usize::from(count) * SECTION_HEADER_BYTES,
        "section table",
    )?;
    let mut candidate: Option<EntrySection> = None;
    for (index, section) in table
        .as_chunks::<SECTION_HEADER_BYTES>()
        .0
        .iter()
        .enumerate()
    {
        if read_u32(section, 4)? != SHT_PROGBITS {
            continue;
        }
        let virtual_address = read_u64(section, 16)?;
        let size_bytes = read_u64(section, 32)?;
        let Some(entry_offset_bytes) = entry_address.checked_sub(virtual_address) else {
            continue;
        };
        // Match the SDK's preference for the smallest enclosing section.
        if entry_offset_bytes < size_bytes
            && candidate
                .as_ref()
                .is_none_or(|previous| size_bytes < previous.size_bytes)
        {
            candidate = Some(EntrySection {
                index,
                virtual_address,
                size_bytes,
                flags: read_u64(section, 8)?,
                entry_offset_bytes,
            });
        }
    }
    Ok(candidate)
}
