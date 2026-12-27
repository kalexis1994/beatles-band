use crate::binary_reader::{HeaderError, read_table, read_u32, read_u64};

pub(crate) const PROGRAM_HEADER_BYTES: usize = 56;
const EXTENDED_SEGMENT_BYTES: usize = 32;
const PT_LOAD: u32 = 1;
const PT_TLS: u32 = 7;
const PT_PROC_PRX_PARAM: u32 = 0x6000_0002;
const ENCRYPTION_COMPLETED: u64 = 1;

#[derive(Debug, PartialEq, Eq)]
pub struct LoadSegment {
    pub virtual_address: u64,
    pub flags: u32,
    pub file_bytes: u64,
    pub memory_bytes: u64,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ThreadLocalStorage {
    pub virtual_address: u64,
    pub file_bytes: u64,
    pub memory_bytes: u64,
}

#[derive(Default)]
pub(crate) struct ProgramLayout {
    pub loads: Vec<LoadSegment>,
    pub encrypted_indices: Vec<usize>,
    pub thread_local_storage: Option<ThreadLocalStorage>,
    pub has_prx_parameters: bool,
}

pub(crate) fn read_program_headers(
    executable: &[u8],
    table_offset: u64,
    extended_offset: u64,
    count: u16,
) -> Result<ProgramLayout, HeaderError> {
    let records = read_table(
        executable,
        table_offset,
        usize::from(count) * PROGRAM_HEADER_BYTES,
        "program header table",
    )?;
    let extended = if extended_offset == 0 {
        None
    } else {
        Some(read_table(
            executable,
            extended_offset,
            usize::from(count) * EXTENDED_SEGMENT_BYTES,
            "extended segment table",
        )?)
    };
    let mut layout = ProgramLayout::default();
    for (index, record) in records
        .as_chunks::<PROGRAM_HEADER_BYTES>()
        .0
        .iter()
        .enumerate()
    {
        let virtual_address = read_u64(record, 16)?;
        let file_bytes = read_u64(record, 32)?;
        let memory_bytes = read_u64(record, 40)?;
        match read_u32(record, 0)? {
            PT_LOAD => {
                layout.loads.push(LoadSegment {
                    virtual_address,
                    flags: read_u32(record, 4)?,
                    file_bytes,
                    memory_bytes,
                });
                if let Some(entries) = extended
                    && file_bytes != 0
                    && read_u64(entries, index * EXTENDED_SEGMENT_BYTES + 24)?
                        == ENCRYPTION_COMPLETED
                {
                    layout.encrypted_indices.push(index);
                }
            }
            PT_TLS => {
                layout.thread_local_storage = Some(ThreadLocalStorage {
                    virtual_address,
                    file_bytes,
                    memory_bytes,
                })
            }
            PT_PROC_PRX_PARAM => layout.has_prx_parameters = true,
            _ => {}
        }
    }
    Ok(layout)
}
