use super::*;

fn synthetic_track(mask: u16) -> Vec<u8> {
    let mut bytes = vec![0; 0x200];
    for (offset, value) in [
        (0x48, 0x80u32),
        (0x4c, 0xc0),
        (0x50, 0xc0),
        (0x74, 1),
        (0x80, 0x40),
        (0x90, 0x100),
        (0x98, 1),
        (0xa0, 1.25f32.to_bits()),
        (0xa4, 1.75f32.to_bits()),
        (0xb0, u32::from(mask) << 16 | 0x8000),
        (0x110, 0x180),
    ] {
        bytes[offset..offset + 4].copy_from_slice(&value.to_be_bytes());
    }
    bytes
}

fn read(bytes: &[u8], address: u32, out: &mut [u8]) -> bool {
    let Some(slice) = bytes
        .get(address as usize..)
        .and_then(|s| s.get(..out.len()))
    else {
        return false;
    };
    out.copy_from_slice(slice);
    true
}

#[test]
fn simultaneous_upper_and_lower_frets_keep_the_same_clock_and_slot_mask() {
    let bytes = synthetic_track(0b01001);
    let mem = Memory(&|a, b| read(&bytes, a, b));
    let mut received = vec![];
    let result = active_gems(&mem, 0x40, |time, end, mask, drawable| {
        received.push((time, end, mask, drawable));
        Some(())
    });
    assert!(result.is_some());
    assert_eq!(received, [(1.25, 1.75, 9, 0x180)]);
    let [low, _, _, high, _] = LAYOUT.positions();
    assert_eq!(low.lane, high.lane);
    assert_ne!(low.row, high.row);
}

#[test]
fn invalid_slot_unowned_record_or_invalid_range_cannot_produce_a_note() {
    for (offset, word) in [
        (0x80, 0x84u32),
        (0x74, 2),
        (0x70, 3),
        (0x90, u32::MAX),
        (0xb0, 32 << 16),
        (0xa0, f32::NAN.to_bits()),
    ] {
        let mut bytes = synthetic_track(1);
        bytes[offset..offset + 4].copy_from_slice(&word.to_be_bytes());
        let mem = Memory(&|a, b| read(&bytes, a, b));
        assert!(active_gems(&mem, 0x40, |_, _, _, _| panic!("invalid gem")).is_none());
    }
}

#[test]
fn standard_controllers_never_access_the_track() {
    let mut session = Session::default();
    session.update(
        &Memory(&|_, _| panic!("unexpected read")),
        true,
        [Some(Style::RockBand); PORT_COUNT],
        [0; PORT_COUNT],
        None,
        &|_| panic!("unexpected edit"),
    );
    assert!(session.tracks.is_empty());
}

#[test]
fn bridge_only_projects_held_slots_and_release_removes_every_indicator() {
    for mask in 0u16..32 {
        let held = std::array::from_fn(|index| mask & (1 << index) != 0);
        for scale in [0.05, 0.12] {
            let blocks = bridge::project_blocks(held, |lane, side, depth, height| {
                let point = [
                    0.33 + (lane as f32 + side) * scale,
                    0.85 - (height + depth) * scale,
                ];
                Some(Mark {
                    point,
                    width: scale,
                })
            })
            .unwrap();
            let mut seen = [false; 5];
            for (lane, block) in blocks.into_iter().enumerate() {
                let Some(block) = block else { continue };
                assert!(block.picks.iter().any(Option::is_some));
                for (position, mark) in block.picks.iter().flatten() {
                    assert_eq!(position.lane, lane);
                    let slot = LAYOUT.slot(*position).unwrap();
                    assert!(!seen[slot]);
                    seen[slot] = true;
                    assert_eq!(
                        mark.point[1],
                        0.85 - bridge::height(*position, mask) * scale
                    );
                }
                if let [Some((_, upper)), Some((_, lower))] = block.picks {
                    assert!(upper.point[1] < lower.point[1]);
                }
            }
            assert_eq!(seen, held);
        }
        let released = bridge::project_blocks([false; 5], |_, _, _, _| {
            panic!("idle bridge projected a block")
        })
        .unwrap();
        assert!(released.iter().all(Option::is_none));
    }
}

#[test]
fn either_row_uses_the_same_strike_position_until_both_are_held() {
    let [white, _, _, black, _] = LAYOUT.positions();
    assert_eq!(bridge::height(white, 1), bridge::height(black, 8));
    assert!(bridge::height(black, 9) > bridge::height(white, 9));
    assert!(bridge::project_blocks([true; 5], |_, _, _, _| None).is_none());
}

#[test]
fn glass_is_taller_than_wide_and_keeps_its_width_for_stacked_picks() {
    for spacing in [0.06, 0.12] {
        let bounds = |mask: u16| {
            let pressed = std::array::from_fn(|i| mask & (1 << i) != 0);
            let blocks = bridge::project_blocks(pressed, |_, x, _, height| {
                Some(Mark {
                    point: [x * spacing, -height * spacing],
                    width: spacing,
                })
            })
            .unwrap();
            let [left, right] = blocks[0].unwrap().front_top;
            (right[0] - left[0], -right[1])
        };
        let (width, height) = bounds(1);
        assert!(width < height && width > 0.38 * spacing);
        assert_eq!(bounds(8), (width, height));
        let (paired_width, paired_height) = bounds(9);
        assert_eq!(paired_width, width);
        assert!(paired_height > height);
    }
}
