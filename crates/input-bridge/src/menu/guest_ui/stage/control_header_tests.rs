use super::*;

#[test]
fn only_the_options_dots_lose_opacity_during_the_controls_draw() {
    const PANEL: u32 = 0x100;
    const POPUP: u32 = 0x180;
    const TABLE: u32 = 0x200;
    const NAME: u32 = 0x300;
    const DOTS: u32 = 0x400;
    const ALPHA: usize = DOTS as usize + 0x3c;
    let mut bytes = vec![0; 0x800];
    for (address, value) in [
        (PANEL, PANEL_DIRECTORY),
        (PANEL + 4, TABLE),
        (PANEL + 8, 1),
        (TABLE, NAME),
        (TABLE + 4, DOTS),
        (DOTS, MATERIAL),
        (DOTS + 12, DOTS),
        (DOTS + 28, PANEL),
    ] {
        bytes[address as usize..][..4].copy_from_slice(&value.to_be_bytes());
    }
    let name = b"options_top_dots.mat";
    bytes[NAME as usize..][..name.len()].copy_from_slice(name);
    let original = 0.1f32.to_be_bytes();
    bytes[ALPHA..][..4].copy_from_slice(&original);
    let bytes = RefCell::new(bytes);
    let read = |address: u32, out: &mut [u8]| {
        out.copy_from_slice(&bytes.borrow()[address as usize..][..out.len()]);
        true
    };
    let draw = |active, restore| {
        control_header(&Memory(&read), PANEL, active, restore, |edit| {
            let (address, value) = edit.bytes();
            assert_eq!(address as usize, ALPHA);
            bytes.borrow_mut()[ALPHA..][..4].copy_from_slice(value);
            true
        })
    };
    assert_eq!(draw(None, 0), None);
    let token = draw(Some(POPUP), 0).unwrap();
    assert_eq!(bytes.borrow()[ALPHA..][..4], [0; 4]);
    assert_eq!(draw(Some(POPUP), 0), None);
    assert_eq!(draw(None, token + 4), None);
    assert_eq!(draw(None, token), Some(token));
    assert_eq!(bytes.borrow()[ALPHA..][..4], original);
    bytes.borrow_mut()[NAME as usize] = b'x';
    assert_eq!(draw(Some(POPUP), 0), None);
}

#[test]
fn only_restore_the_visible_header_hidden_for_this_panel_draw() {
    const PANEL: u32 = 0x100;
    const TABLE: u32 = 0x200;
    const NAME: u32 = 0x300;
    const LABEL_BASE: u32 = 0x400;
    let mut bytes = vec![0; 0x800];
    for (address, value) in [
        (PANEL, PANEL_DIRECTORY),
        (PANEL + 4, TABLE),
        (PANEL + 8, 1),
        (TABLE, NAME),
        (TABLE + 4, LABEL_BASE + 0x238),
        (LABEL_BASE, LABEL),
        (LABEL_BASE + 0x238, 0xabafd0),
        (LABEL_BASE + 0x244, LABEL_BASE + 0x238),
        (LABEL_BASE + 0x254, PANEL),
    ] {
        bytes[address as usize..][..4].copy_from_slice(&value.to_be_bytes());
    }
    bytes[NAME as usize..][..10].copy_from_slice(b"header.lbl");
    let bytes = RefCell::new(bytes);
    let read = |address: u32, out: &mut [u8]| {
        let source = bytes.borrow();
        let Some(value) = source
            .get(address as usize..)
            .and_then(|v| v.get(..out.len()))
        else {
            return false;
        };
        out.copy_from_slice(value);
        true
    };
    let memory = Memory(&read);
    let draw = |restore| {
        control_header(&memory, PANEL, Some(PANEL), restore, |edit| {
            let (address, value) = edit.bytes();
            assert_eq!(address, LABEL_BASE + 4);
            bytes.borrow_mut()[address as usize] = value[0];
            true
        })
    };
    assert_eq!(draw(0), None);
    bytes.borrow_mut()[LABEL_BASE as usize + 4] = 1;
    let token = draw(0).unwrap();
    assert_eq!(draw(0), None);
    assert_eq!(draw(token + 4), None);
    assert_eq!(draw(token), Some(token));
    assert_eq!(bytes.borrow()[LABEL_BASE as usize + 4], 1);
    bytes.borrow_mut()[NAME as usize] = b'x';
    assert_eq!(draw(0), None);
}
