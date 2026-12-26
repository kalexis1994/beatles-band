use crate::binary_reader::{HeaderError, read_table, read_u16, read_u64};
use crate::program_headers::{PROGRAM_HEADER_BYTES, read_program_headers};
use crate::section_table::{SECTION_HEADER_BYTES, find_entry_section};
use crate::{EntrySection, LoadSegment, ThreadLocalStorage};

const ELF_MACHINE_PPC64: u16 = 21;

#[derive(Debug)]
pub struct ExecutableHeader {
    pub entry_address: u64,
    pub section_count: u16,
    pub entry_section: Option<EntrySection>,
    pub program_header_count: u16,
    pub load_segments: Vec<LoadSegment>,
    /// Original program header indices, including gaps for non-loadable segments.
    pub encrypted_load_indices: Vec<usize>,
    pub thread_local_storage: Option<ThreadLocalStorage>,
    pub has_prx_parameters: bool,
}

/// Inspect the container and its embedded ELF64 header without reading game code.
pub fn read_executable_header(executable: &[u8]) -> Result<ExecutableHeader, HeaderError> {
    if !executable.starts_with(b"SCE\0") {
        return Err(HeaderError::InvalidSelfMagic);
    }
    // Physical table offsets in SELF differ from the ELF's logical offsets.
    let elf = read_table(executable, read_u64(executable, 0x30)?, 64, "ELF header")?;
    if !elf.starts_with(b"\x7fELF\x02\x02") || read_u16(elf, 18)? != ELF_MACHINE_PPC64 {
        return Err(HeaderError::UnsupportedArchitecture);
    }
    let entry_address = read_u64(elf, 24)?;
    let program_header_count = read_u16(elf, 56)?;
    let section_count = read_u16(elf, 60)?;
    if usize::from(read_u16(elf, 54)?) != PROGRAM_HEADER_BYTES {
        return Err(HeaderError::InvalidRecordSize("program header"));
    }
    if section_count > 0 && usize::from(read_u16(elf, 58)?) != SECTION_HEADER_BYTES {
        return Err(HeaderError::InvalidRecordSize("section header"));
    }

    let layout = read_program_headers(
        executable,
        read_u64(executable, 0x38)?,
        read_u64(executable, 0x48)?,
        program_header_count,
    )?;
    let entry_section = find_entry_section(
        executable,
        read_u64(executable, 0x40)?,
        section_count,
        entry_address,
    )?;
    Ok(ExecutableHeader {
        entry_address,
        section_count,
        entry_section,
        program_header_count,
        load_segments: layout.loads,
        encrypted_load_indices: layout.encrypted_indices,
        thread_local_storage: layout.thread_local_storage,
        has_prx_parameters: layout.has_prx_parameters,
    })
}
