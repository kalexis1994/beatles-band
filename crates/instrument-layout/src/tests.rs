use super::*;

#[test]
fn each_mode_chooses_a_compatible_five_fret_layout() {
    for mode in [Mode::Guitar, Mode::GuitarPro, Mode::GuitarLive] {
        let layout = mode.five_fret();
        let count = layout.rows() * layout.lanes();
        for mask in 0..32 {
            let mut buttons = vec![false; count];
            for (slot, position) in layout.positions().into_iter().enumerate() {
                assert_eq!(layout.slot(position), Some(slot));
                buttons[layout.buttons()[slot]] = mask & (1 << slot) != 0;
            }
            for unused in [false, true] {
                if mode == Mode::GuitarLive {
                    buttons[2] = unused;
                }
                assert_eq!(
                    layout.held(&buttons),
                    Some(std::array::from_fn(|i| mask & (1 << i) != 0))
                );
            }
        }
    }
    assert_eq!(
        Mode::GuitarLive.adaptation(Format::FiveFret),
        Some(Adaptation::FiveToSix)
    );
    assert_eq!(
        Mode::GuitarPro.adaptation(Format::FiveFret),
        Some(Adaptation::LegacyFrets)
    );
    assert_eq!(Mode::GuitarLive.adaptation(Format::Strings), None);
    assert_eq!(Mode::Guitar.adaptation(Format::SixFret), None);
}

#[test]
fn a_different_device_can_use_reversed_rows_without_changes_to_the_translator() {
    let Ok(layout) = Layout::new(2, 2, [3, 2, 1, 0]) else {
        panic!("valid grid")
    };
    assert_eq!(
        layout.held(&[true, true, false, false]),
        Some([false, false, true, true])
    );
    assert_eq!(layout.slot(Position { lane: 1, row: 1 }), Some(0));
    assert_eq!(layout.slot(Position { lane: 2, row: 0 }), None);
    assert_eq!(layout.held(&[true]), None);
}

#[test]
fn invalid_mappings_fail_before_a_song_starts() {
    assert_eq!(
        Layout::new(usize::MAX, 2, [0]),
        Err(LayoutError::InvalidDimensions)
    );
    assert_eq!(Layout::new(3, 2, [6]), Err(LayoutError::UnreachableSlot));
    assert_eq!(Layout::new(3, 2, [1, 1]), Err(LayoutError::DuplicateButton));
}
