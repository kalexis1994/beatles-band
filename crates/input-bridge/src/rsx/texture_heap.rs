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
