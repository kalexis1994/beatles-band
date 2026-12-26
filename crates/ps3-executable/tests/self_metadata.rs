use ps3_executable::{HeaderError, read_executable_header};

const ELF_OFFSET: usize = 128;
const PROGRAM_TABLE: usize = 192;
const SEGMENT_TABLE: usize = 304;
const SECTION_TABLE: usize = 368;
const INPUT_BYTES: usize = SECTION_TABLE + 64;

/// Two program headers (TLS, LOAD) and one section containing the entry.
fn synthetic_executable() -> [u8; INPUT_BYTES] {
    let mut image = [0; INPUT_BYTES];
    image[..4].copy_from_slice(b"SCE\0");
    for (field, offset) in [
        (0x30, ELF_OFFSET),
        (0x38, PROGRAM_TABLE),
        (0x40, SECTION_TABLE),
        (0x48, SEGMENT_TABLE),
    ] {
        image[field..field + 8].copy_from_slice(&(offset as u64).to_be_bytes());
    }

    let elf = &mut image[ELF_OFFSET..PROGRAM_TABLE];
    elf[..6].copy_from_slice(b"\x7fELF\x02\x02");
    elf[18..20].copy_from_slice(&21u16.to_be_bytes());
    elf[24..32].copy_from_slice(&0x4008u64.to_be_bytes());
    for (offset, value) in [(54, 56u16), (56, 2), (58, 64), (60, 1)] {
        elf[offset..offset + 2].copy_from_slice(&value.to_be_bytes());
    }

    let (tls, load) = image[PROGRAM_TABLE..SEGMENT_TABLE].split_at_mut(56);
    tls[0..4].copy_from_slice(&7u32.to_be_bytes());
    tls[40..48].copy_from_slice(&128u64.to_be_bytes());
    load[0..4].copy_from_slice(&1u32.to_be_bytes());
    load[32..40].copy_from_slice(&16u64.to_be_bytes());
    load[40..48].copy_from_slice(&32u64.to_be_bytes());
    image[SEGMENT_TABLE + 63] = 1;

    let section = &mut image[SECTION_TABLE..];
    section[..4].fill(0);
    section[4..8].copy_from_slice(&1u32.to_be_bytes());
    section[16..24].copy_from_slice(&0x4000u64.to_be_bytes());
    section[32..40].copy_from_slice(&16u64.to_be_bytes());
    image
}

#[test]
fn preserves_program_indices_when_tls_precedes_load() -> Result<(), HeaderError> {
    let header = read_executable_header(&synthetic_executable())?;
    assert_eq!(header.encrypted_load_indices, [1]);
    assert_eq!(header.load_segments.len(), 1);
    assert_eq!(
        header.thread_local_storage.map(|tls| tls.memory_bytes),
        Some(128)
    );
    assert_eq!(
        header.entry_section.map(|entry| entry.entry_offset_bytes),
        Some(8)
    );
    Ok(())
}

#[test]
fn rejects_every_truncated_prefix() {
    let image = synthetic_executable();
    for length in 0..image.len() {
        assert!(
            read_executable_header(&image[..length]).is_err(),
            "length {length}"
        );
    }
}

#[test]
fn rejects_overflowing_table_offsets() {
    for offset in [0x30, 0x38, 0x40, 0x48] {
        let mut image = synthetic_executable();
        image[offset..offset + 8].fill(0xff);
        assert!(matches!(
            read_executable_header(&image),
            Err(HeaderError::InvalidRange(_))
        ));
    }
}

#[test]
fn end_of_section_is_exclusive() -> Result<(), HeaderError> {
    let mut image = synthetic_executable();
    image[ELF_OFFSET + 24..ELF_OFFSET + 32].copy_from_slice(&0x4010u64.to_be_bytes());
    assert!(read_executable_header(&image)?.entry_section.is_none());
    Ok(())
}

#[test]
fn rejects_little_endian_elf() {
    let mut image = synthetic_executable();
    image[ELF_OFFSET + 5] = 1;
    assert!(matches!(
        read_executable_header(&image),
        Err(HeaderError::UnsupportedArchitecture)
    ));
}
