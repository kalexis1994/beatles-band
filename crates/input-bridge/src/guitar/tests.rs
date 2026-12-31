use super::{Model, Player, Snapshot};
use input_prompts::controls::Button::*;
use std::time::{Duration, Instant};

fn packet(frets: u8) -> [u8; 27] {
    let mut bytes = [0; 27];
    bytes[0] = frets;
    bytes[2] = 8;
    bytes[4] = 128;
    bytes
}

fn sample(model: Model, bytes: &[u8]) -> Snapshot {
    let now = Instant::now();
    let mut player = Player::default();
    assert!(player.push(model, bytes, now));
    player.poll(now)
}

#[test]
fn exact_receivers_exclude_drums_and_unrelated_controllers() {
    for (product, model) in [
        (0x200, Model::RockBand),
        (0x100, Model::GuitarHero),
        (0x74b, Model::Live),
        (0x2430, Model::Mustang),
        (0x2538, Model::Squier),
    ] {
        assert_eq!(Model::identify(0x12ba, product), Some(model));
        assert_eq!(Model::identify(0x54c, product), None);
    }
    assert_eq!(Model::identify(0x12ba, 0x210), None);
}

#[test]
fn all_five_fret_chords_agree_despite_swapped_yellow_and_blue() {
    for bits in 0..32u8 {
        let mut rb = packet(bits);
        rb[5] = 255;
        let mut gh = packet((bits & !9) | ((bits & 1) << 3) | ((bits & 8) >> 3));
        gh[2] = 31;
        gh[5] = 255;
        let frame = sample(Model::RockBand, &rb);
        assert_eq!(frame, sample(Model::GuitarHero, &gh));
        assert_eq!(frame.buttons.count_ones(), bits.count_ones());
        assert_eq!(frame.whammy, 255);
    }
    let mut solo = packet(64 | 8);
    solo[1] = 3;
    solo[2] = 4;
    let frame = sample(Model::RockBand, &solo);
    assert!(frame.start());
    assert_eq!(
        frame.buttons,
        Start as u16 | Select as u16 | Triangle as u16 | Down as u16 | LeftTrigger as u16
    );
    let mut gh = packet(1);
    gh[5] = 127;
    assert_eq!(
        sample(Model::GuitarHero, &gh),
        Snapshot {
            buttons: Triangle as u16,
            whammy: 0
        }
    );
}

#[test]
fn live_maps_both_rows_and_keeps_yellow_held_until_both_positions_release() {
    let now = Instant::now();
    let mut player = Player::default();
    for frets in [8, 9, 1, 0] {
        let mut live = packet(frets);
        live[2] = 15;
        assert!(player.push(Model::Live, &live, now));
    }
    assert_eq!(player.poll(now).buttons, Triangle as u16);
    assert_eq!(player.poll(now).buttons, 0);
    for (position, expected) in [
        (2, Cross),
        (4, Circle),
        (8, Triangle),
        (1, Triangle),
        (16, Square),
        (32, LeftBumper),
    ] {
        let mut live = packet(position);
        live[4] = 0;
        live[6] = 255;
        let frame = sample(Model::Live, &live);
        assert_eq!(frame.buttons, expected as u16 | Up as u16);
        assert_eq!(frame.whammy, 255);
    }
}

#[test]
fn pro_prefers_legacy_colors_and_a_pick_chord_strums_once() {
    let now = Instant::now();
    for model in [Model::Mustang, Model::Squier] {
        let mut player = Player::default();
        let mut pro = packet(0);
        pro[5] = 2;
        pro[9] = 128 | 40;
        pro[13] = 128;
        let chord = Cross as u16 | LeftBumper as u16;
        for (a, b, expected) in [
            (40, 0, 0),
            (62, 90, Down as u16),
            (62, 90, 0),
            (62, 0, 0),
            (53, 0, Up as u16),
        ] {
            pro[9] = 128 | a;
            pro[14] = b;
            assert!(player.push(model, &pro, now));
            assert_eq!(player.poll(now).buttons, chord | expected);
        }
    }
}

#[test]
fn pro_positions_obey_fret_limits_and_support_a_five_fret_fallback() {
    let mut pro = packet(0);
    pro[5..7].copy_from_slice(&(1u16 | (5 << 5) | (17 << 10)).to_le_bytes());
    pro[7..9].copy_from_slice(&(2u16 | (3 << 5) | (4 << 10)).to_le_bytes());
    assert_eq!(
        sample(Model::Mustang, &pro).buttons,
        Cross as u16 | Circle as u16 | Triangle as u16 | Square as u16 | LeftBumper as u16
    );
    pro[5] = 22;
    assert!(Model::Mustang.decode(&pro).is_none());
    assert!(Model::Squier.decode(&pro).is_some());
    pro[5] = 23;
    assert!(Model::Squier.decode(&pro).is_none());
}

#[test]
fn rejects_incomplete_or_unknown_reports_without_changing_the_previous_state() {
    let mut player = Player::default();
    let now = Instant::now();
    let mut bytes = vec![0];
    bytes.extend(packet(2));
    assert!(player.push(Model::RockBand, &bytes, now));
    bytes[0] = 1;
    assert!(!player.push(Model::RockBand, &bytes, now));
    assert!(!player.push(Model::RockBand, &bytes[..26], now));
    assert!(!player.push(Model::RockBand, &[255; 27], now));
    assert_eq!(player.latest().buttons, Cross as u16);
}

#[test]
fn fast_strums_survive_duplicate_packets_and_do_not_replay_after_a_stall() {
    let now = Instant::now();
    let mut player = Player::default();
    let mut other = Player::default();
    for direction in [4, 4, 8, 4, 8] {
        let mut bytes = packet(4);
        bytes[2] = direction;
        assert!(player.push(Model::RockBand, &bytes, now));
    }
    for expected in [Down as u16, 0, Down as u16, 0] {
        assert_eq!(player.poll(now).buttons, Circle as u16 | expected);
        assert_eq!(other.poll(now), Snapshot::default());
    }
    assert!(player.push(Model::RockBand, &packet(2), now));
    assert!(player.push(Model::RockBand, &packet(0), now));
    assert_eq!(
        player.poll(now + Duration::from_secs(1)),
        Snapshot::default()
    );
}

#[test]
fn pro_strum_releases_without_a_second_hid_packet() {
    let now = Instant::now();
    let mut player = Player::default();
    let mut pro = packet(0);
    assert!(player.push(Model::Mustang, &pro, now));
    pro[9] = 128 | 50;
    assert!(player.push(Model::Mustang, &pro, now));
    assert_eq!(player.poll(now).buttons, Cross as u16 | Down as u16);
    assert_eq!(player.poll(now).buttons, Cross as u16);
}

#[test]
fn analog_motion_and_overflow_do_not_resurrect_old_buttons() {
    let now = Instant::now();
    let mut player = Player::default();
    let mut report = packet(0);
    for i in 0..=32 {
        report[0] = if i % 2 == 0 { 4 } else { 0 };
        assert!(player.push(Model::RockBand, &report, now));
    }
    for value in 0..=255 {
        report[5] = value;
        assert!(player.push(Model::RockBand, &report, now));
    }
    assert_eq!(player.pending.len(), 1);
    assert_eq!(
        player.poll(now),
        Snapshot {
            buttons: Circle as u16,
            whammy: 255
        }
    );
}

#[test]
fn guitar_navigation_uses_the_same_colors_and_strum_as_the_lobby() {
    use crate::local_lobby::LocalLobby;
    use band_lobby::DeviceKind;
    let mut lobby = LocalLobby::default();
    lobby.connection(1, Some(DeviceKind::Guitar));
    let Some(menu) = lobby.physical_menu(1) else {
        panic!("Guitar should have instrument controls")
    };
    let mut live = packet(2);
    let confirm = sample(Model::Live, &live);
    assert_eq!(menu.buttons(confirm.buttons, true), Cross as u16);
    live[0] = 0;
    live[4] = 0;
    let up = sample(Model::Live, &live);
    assert_eq!(menu.buttons(up.buttons, true), Left as u16);
}
