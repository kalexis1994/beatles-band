use startup_image::{BASE, READ_ONLY};
use std::{collections::BTreeSet, ops::Range};

const BRANCH_TO_COUNT_REGISTER: u32 = 0x4e80_0420;
const CODE: Range<usize> = BASE + 0x200..READ_ONLY.start;

fn word(bytes: &[u8], address: usize) -> Option<u32> {
    let start = address.checked_sub(BASE)?;
    Some(u32::from_be_bytes(
        bytes.get(start..)?.get(..4)?.try_into().ok()?,
    ))
}

/// The linker stores relative offsets immediately after bctr. Require a
/// pointer from initialized globals and aligned targets in the text section.
pub fn collect(bytes: &[u8], globals: Range<usize>) -> Vec<Range<usize>> {
    let mut starts = BTreeSet::new();
    for address in globals.step_by(4) {
        let Some(start) = word(bytes, address).map(|v| v as usize) else {
            break;
        };
        if CODE.contains(&start)
            && start.is_multiple_of(4)
            && word(bytes, start - 4) == Some(BRANCH_TO_COUNT_REGISTER)
        {
            starts.insert(start);
        }
    }
    let mut tables = Vec::new();
    for start in starts {
        let mut end = start;
        while end < CODE.end {
            let Some(offset) = word(bytes, end) else {
                break;
            };
            let target = (start as u32).wrapping_add(offset) as usize;
            if !CODE.contains(&target) || !target.is_multiple_of(4) {
                break;
            }
            end += 4;
        }
        if end - start >= 8 {
            tables.push(start..end);
        }
    }
    tables
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn requires_a_reference_and_a_branch_and_stops_at_code() {
        let mut bytes = vec![0; 0x300];
        for (offset, value) in [
            (0, 0x10204),
            (4, 0x10204),
            (0x200, BRANCH_TO_COUNT_REGISTER),
            (0x204, 12),
            (0x208, 16),
            (0x20c, 0x60000000),
        ] {
            bytes[offset..offset + 4].copy_from_slice(&value.to_be_bytes());
        }
        let ranges = collect(&bytes, BASE..BASE + 8);
        assert_eq!(ranges.len(), 1);
        assert_eq!(ranges[0], 0x10204..0x1020c);
        bytes[0x200] = 0;
        assert!(collect(&bytes, BASE..BASE + 8).is_empty());
    }
}
