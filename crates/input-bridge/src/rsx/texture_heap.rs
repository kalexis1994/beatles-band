//! A device-local arena for the first compressed texture uploads. Slots
//! never overlap or return to the allocator while the GPU can reference them.
//! Later allocations fall back to the renderer's normal resource lifetime.

#[unsafe(no_mangle)]
pub extern "C" fn band_texture_heap_offset(
    used: u64,
    capacity: u64,
    size: u64,
    alignment: u64,
) -> u64 {
    placement(used, capacity, size, alignment).unwrap_or(u64::MAX)
}

fn placement(used: u64, capacity: u64, size: u64, alignment: u64) -> Option<u64> {
    if size == 0 || !alignment.is_power_of_two() {
        return None;
    }
    let start = used.checked_next_multiple_of(alignment)?;
    (start.checked_add(size)? <= capacity).then_some(start)
}

#[test]
fn placement_honors_driver_alignment_capacity_and_overflow() {
    assert_eq!(placement(1, 128, 64, 64), Some(64));
    assert_eq!(placement(65, 128, 64, 64), None);
    assert_eq!(placement(0, 128, 0, 64), None);
    assert_eq!(placement(0, 128, 64, 0), None);
    assert_eq!(placement(0, 128, 64, 3), None);
    assert_eq!(placement(1, u64::MAX, u64::MAX, 1), None);
    assert_eq!(placement(u64::MAX, u64::MAX, 1, 64), None);
}

const MAX_LEVELS: usize = 6 * 14;

#[repr(u32)]
#[derive(Debug, PartialEq, Eq)]
pub enum UploadPlan {
    Reject,
    Append,
    Rewind,
}

/// Plan all faces and mips before recording the first D3D12 copy. The adapter
/// supplies a fully initialized array of [row bytes, row count] pairs.
/// Already submitted copies retain their bytes until the next completed fence.
#[unsafe(no_mangle)]
pub extern "C" fn band_texture_upload_plan(
    extents: &[[u32; 2]; MAX_LEVELS],
    count: u32,
    used: u32,
    capacity: u32,
) -> UploadPlan {
    let Some(bytes) = extents.get(..count as usize).and_then(staging_bytes) else {
        return UploadPlan::Reject;
    };
    if used > capacity || bytes == 0 || bytes > capacity {
        return UploadPlan::Reject;
    }
    match placement(used.into(), capacity.into(), bytes.into(), 512) {
        Some(_) => UploadPlan::Append,
        None => UploadPlan::Rewind,
    }
}

fn staging_bytes(levels: &[[u32; 2]]) -> Option<u32> {
    levels.iter().try_fold(0u32, |end, &[row_bytes, rows]| {
        if row_bytes == 0 || rows == 0 {
            return None;
        }
        let pitch = row_bytes.checked_next_multiple_of(256)?;
        end.checked_next_multiple_of(512)?
            .checked_add(pitch.checked_mul(rows)?)
    })
}

#[test]
fn pending_uploads_only_retire_if_the_whole_chain_needs_the_space() {
    let mut levels = [[1, 1]; MAX_LEVELS];
    levels[0] = [257, 2];
    let plan = |used, capacity| band_texture_upload_plan(&levels, 3, used, capacity);
    assert_eq!(plan(1, 2304), UploadPlan::Append);
    assert_eq!(plan(1, 2303), UploadPlan::Rewind);
    assert_eq!(plan(0, 1792), UploadPlan::Append);
    assert_eq!(plan(0, 1791), UploadPlan::Reject);
    assert_eq!(plan(4097, 4096), UploadPlan::Reject);
}

#[test]
fn cubemap_checks_the_last_face_and_rejects_invalid_footprints() {
    let mut levels = [[1, 1]; MAX_LEVELS];
    let plan = |levels: &[[u32; 2]; MAX_LEVELS], count| {
        band_texture_upload_plan(levels, count, 0, 84 * 512)
    };
    assert_eq!(plan(&levels, 84), UploadPlan::Append);
    assert_eq!(plan(&levels, 85), UploadPlan::Reject);
    assert_eq!(plan(&levels, 0), UploadPlan::Reject);
    for invalid in [[1, 3], [0, 1], [1, 0], [u32::MAX, 1], [256, u32::MAX]] {
        levels[83] = invalid;
        assert_eq!(plan(&levels, 84), UploadPlan::Reject);
    }
}
