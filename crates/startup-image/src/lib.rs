//! Memory contract for the two supported disc builds. All addresses are guest
//! virtual addresses. The linked PPU functions run on the host.
pub mod executable;
pub mod module;
mod switch_tables;
use ps3_disc::Edition;
use std::ops::Range;

pub const BASE: usize = 0x10000;
pub const READ_ONLY: Range<usize> = 0xa142f0..0xaafbe0;
pub const WRITABLE: Range<usize> = 0xab0000..0xbbde80;
pub const END: usize = 0xd6e8b8;
pub const ENTRY: u32 = 0xb345b8;

/// Regional size in KiB and inclusive byte limit used by the two PPU checks.
pub fn capacity_kib(edition: Edition) -> u32 {
    match edition {
        Edition::Europe => 52,
        Edition::UnitedStates => 50,
    }
}

pub fn byte_limit(edition: Edition) -> u32 {
    capacity_kib(edition) * 1024 - 1
}

fn split(bytes: &[u8], count: usize) -> Option<(&[u8], &[u8])> {
    bytes.split_at_checked(count)
}

fn word(bytes: &[u8]) -> Option<usize> {
    Some(u32::from_be_bytes(bytes.try_into().ok()?) as usize)
}

/// Each relative switch table precedes its first branch destination. Validate
/// every record before writing anything into guest memory.
fn tables(mut bytes: &[u8]) -> Option<Vec<(usize, &[u8])>> {
    let mut records = Vec::new();
    let mut previous_end = BASE + 0x200;
    while !bytes.is_empty() {
        let (header, rest) = split(bytes, 8)?;
        let start = word(&header[..4])?;
        let length = word(&header[4..])?;
        let end = start.checked_add(length)?;
        if start < previous_end
            || start % 4 != 0
            || length < 8
            || length % 4 != 0
            || end > READ_ONLY.start
        {
            return None;
        }
        let (offsets, rest) = split(rest, length)?;
        records.push((start, offsets));
        previous_end = end;
        bytes = rest;
    }
    Some(records)
}

/// The destination starts at BASE. Restore initialized bytes and zero BSS.
/// The packed stream contains no ELF header or contiguous PPU code segment.
pub fn initialize(memory: &mut [u8], packed: &[u8], edition: Edition) -> Option<u32> {
    let memory = memory.get_mut(..END - BASE)?;
    let (id, rest) = split(packed, 9)?;
    if id != edition.title_id().as_bytes() {
        return None;
    }
    let (constants, rest) = split(rest, READ_ONLY.len())?;
    let (globals, rest) = split(rest, WRITABLE.len())?;
    let switches = tables(rest)?;
    if switches.is_empty()
        || word(globals.get(ENTRY as usize - WRITABLE.start..)?.get(..4)?)? != 0x10230
    {
        return None;
    }
    memory.fill(0);
    memory[READ_ONLY.start - BASE..READ_ONLY.end - BASE].copy_from_slice(constants);
    memory[WRITABLE.start - BASE..WRITABLE.end - BASE].copy_from_slice(globals);
    for (start, offsets) in switches {
        memory[start - BASE..start - BASE + offsets.len()].copy_from_slice(offsets);
    }
    Some(ENTRY)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn regional_limits_come_from_the_mounted_edition() {
        assert_eq!(byte_limit(Edition::Europe), 0xcfff);
        assert_eq!(byte_limit(Edition::UnitedStates), 0xc7ff);
    }

    #[test]
    fn rejects_truncated_overlapping_and_out_of_range_tables() {
        let mut bytes = vec![0, 1, 2, 0, 0, 0, 0, 8, 0, 0, 0, 8, 0, 0, 0, 12];
        assert!(tables(&bytes).is_some());
        assert!(tables(&bytes[..15]).is_none());
        bytes.extend_from_within(..);
        assert!(tables(&bytes).is_none());
        bytes[0] = 0xff;
        assert!(tables(&bytes[..16]).is_none());
    }

    #[test]
    fn restores_tables_and_zeroes_bss_only_after_validation() {
        let mut memory = vec![0xaa; END - BASE + 1];
        let mut packed = b"BLES00532".to_vec();
        packed.resize(9 + READ_ONLY.len() + WRITABLE.len(), 0);
        let entry = 9 + READ_ONLY.len() + ENTRY as usize - WRITABLE.start;
        packed[entry..entry + 4].copy_from_slice(&0x10230u32.to_be_bytes());
        packed.extend([0, 1, 2, 0, 0, 0, 0, 8, 0, 0, 0, 8, 0, 0, 0, 12]);
        assert_eq!(
            initialize(&mut memory, &packed, Edition::UnitedStates),
            None
        );
        assert_eq!(
            initialize(&mut memory[..END - BASE - 1], &packed, Edition::Europe),
            None
        );
        assert_eq!(memory[0], 0xaa);
        assert_eq!(
            initialize(&mut memory, &packed, Edition::Europe),
            Some(ENTRY)
        );
        assert_eq!(memory[0x207], 12);
        assert_eq!(memory[END - BASE - 1..], [0, 0xaa]);
    }
}
