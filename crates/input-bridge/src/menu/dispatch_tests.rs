use super::dispatch::{Action, Guest};
use input_prompts::controls::Button;
use std::cell::RefCell;

const HEADER: u32 = 0x1100_0000;
const ARRAY: u32 = 0x1100_0100;
const NODES: u32 = 0x1100_0200;
const SLIDER: u32 = 0x1200_0000;

#[derive(Default)]
struct Recorder {
    calls: RefCell<Vec<(u32, [u64; 4])>>,
    writes: RefCell<Vec<(u32, Vec<u8>)>>,
    reject: u32,
}

impl Guest for Recorder {
    fn call(&self, entry: u32, args: [u64; 4]) -> Option<u32> {
        let mut calls = self.calls.borrow_mut();
        calls.push((entry, args));
        if self.reject == entry {
            return None;
        }
        if entry == 0x005c_bc18 {
            return Some(if calls.len() == 1 { HEADER } else { ARRAY });
        }
        Some(0)
    }
    fn word(&self, address: u32) -> Option<u32> {
        match address {
            HEADER => Some(100),
            ARRAY => Some(NODES),
            a if a == ARRAY + 8 => Some(0x40001),
            a if a == SLIDER + 0x150 => Some(11),
            _ => None,
        }
    }
    fn initialize(&self, address: u32, bytes: &[u8]) -> bool {
        self.writes.borrow_mut().push((address, bytes.to_vec()));
        true
    }
}

#[test]
fn list_confirmation_respects_game_routing_while_focus_stays_direct() {
    let guest = Recorder::default();
    assert_eq!(Action::Confirm.dispatch(&guest), Button::Cross as u16);
    assert_eq!(Action::Back.dispatch(&guest), Button::Circle as u16);
    for action in [
        Action::Focus {
            directory: 50,
            component: 10,
        },
        Action::Scroll {
            component: 101,
            delta: -2,
        },
        Action::SetListWindow {
            component: 101,
            selected: 26,
            first: 23,
        },
        Action::Activate {
            component: 10,
            player: 25,
        },
    ] {
        assert_eq!(action.dispatch(&guest), 0);
    }
    assert_eq!(
        guest.calls.into_inner(),
        [
            (0x0038_b538, [50, 10, 0x00a5_e3b0, 0]),
            (0x0039_d080, [101, -2i64 as u64, 0, 0]),
            (0x0039_d4f8, [101, 26, 23, 0]),
            (0x0039_f838, [101, 101 + 0x194, 0, 0]),
            (0x0039_5de0, [10, 25, 0, 0]),
        ]
    );
}

#[test]
fn rejected_list_seek_never_notifies_the_preview() {
    let guest = Recorder {
        reject: 0x0039_d4f8,
        ..Default::default()
    };
    for component in [101, u32::MAX] {
        let action = Action::SetListWindow {
            component,
            selected: 26,
            first: 23,
        };
        assert_eq!(action.dispatch(&guest), 0);
    }
    assert_eq!(guest.calls.into_inner(), [(0x0039_d4f8, [101, 26, 23, 0])]);
}

fn change() -> Action {
    Action::SetSlider {
        component: SLIDER,
        player: 25,
        target: 0,
    }
}

#[test]
fn seek_emits_one_native_message_and_no_pad_buttons() {
    let guest = Recorder::default();
    assert_eq!(change().dispatch(&guest), 0);
    let arguments = [100u32, 5, SLIDER + 0x15c, 4, 25, 4]
        .into_iter()
        .flat_map(u32::to_be_bytes)
        .collect::<Vec<_>>();
    assert_eq!(
        guest.writes.into_inner(),
        [
            (HEADER + 4, ARRAY.to_be_bytes().to_vec()),
            (NODES + 8, arguments)
        ]
    );
    let calls = guest.calls.into_inner();
    assert_eq!(
        calls[4..],
        [
            (0x003b_b020, [SLIDER.into(), 0, 0, 0]),
            (
                0x000c_76e0,
                [(HEADER + 8).into(), super::BAND_UI.into(), ARRAY.into(), 0]
            ),
            (0x0058_72c0, [(HEADER + 8).into(), (NODES + 8).into(), 0, 0]),
            (0x007d_2640, [HEADER.into(), 0, 0, 0]),
            (0x005c_bd90, [16, HEADER.into(), 0, 0]),
        ]
    );
}

#[test]
fn missing_dispatch_rolls_back_and_releases_the_message_once() {
    let guest = Recorder {
        reject: 0x000c_76e0,
        ..Recorder::default()
    };
    assert_eq!(change().dispatch(&guest), 0);
    let calls = guest.calls.into_inner();
    let positions: Vec<_> = calls
        .iter()
        .filter(|(entry, _)| *entry == 0x003b_b020)
        .map(|(_, args)| args[1])
        .collect();
    assert_eq!(positions, [0, 11]);
    assert_eq!(
        calls[7..],
        [
            (0x007d_2640, [HEADER.into(), 0, 0, 0]),
            (0x005c_bd90, [16, HEADER.into(), 0, 0]),
        ]
    );
}

#[test]
fn failed_message_construction_never_touches_the_slider() {
    let guest = Recorder {
        reject: 0x0057_62f8,
        ..Recorder::default()
    };
    assert_eq!(change().dispatch(&guest), 0);
    let calls = guest.calls.into_inner();
    assert_eq!(
        calls[3..],
        [
            (0x005c_bd90, [16, ARRAY.into(), 0, 0]),
            (0x005c_bd90, [16, HEADER.into(), 0, 0]),
        ]
    );
}
