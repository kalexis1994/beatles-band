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

fn rock_band_packet(frets: u8) -> [u8; 27] {
    let mut report = packet(frets);
    report[6] = 0x7f;
    report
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
        assert_eq!(Model::identify(0x12ba, product, 0x108), Some(model));
        assert_eq!(Model::identify(0x54c, product, 5), None);
    }
    assert_eq!(Model::identify(0x12ba, 0x210, 0), None);
}

#[test]
fn all_five_fret_chords_agree_despite_swapped_yellow_and_blue() {
    for bits in 0..32u8 {
        let mut rb = rock_band_packet(bits);
        rb[5] = 255;
        let mut gh = packet((bits & !9) | ((bits & 1) << 3) | ((bits & 8) >> 3));
        gh[2] = 31;
        gh[5] = 255;
        let frame = sample(Model::RockBand, &rb);
        assert_eq!(frame, sample(Model::GuitarHero, &gh));
        assert_eq!(frame.buttons.count_ones(), bits.count_ones());
        assert_eq!(frame.whammy, 255);
    }
    let mut solo = rock_band_packet(64 | 8);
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
            whammy: 0,
            ..Snapshot::default()
        }
    );
}

#[test]
fn live_maps_three_white_and_two_black_frets_and_ignores_the_spare() {
    assert_eq!(sample(Model::Live, &packet(8)), Snapshot::default());
    assert_eq!(
        sample(Model::Live, &packet(1 | 2 | 8)).buttons,
        Cross as u16 | Square as u16
    );
    for (position, expected) in [
        (1, Cross),
        (16, Circle),
        (32, Triangle),
        (2, Square),
        (4, LeftBumper),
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
    bytes.extend(rock_band_packet(2));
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
        let mut bytes = rock_band_packet(4);
        bytes[2] = direction;
        assert!(player.push(Model::RockBand, &bytes, now));
    }
    for expected in [Down as u16, 0, Down as u16, 0] {
        assert_eq!(player.poll(now).buttons, Circle as u16 | expected);
        assert_eq!(other.poll(now), Snapshot::default());
    }
    assert!(player.push(Model::RockBand, &rock_band_packet(2), now));
    assert!(player.push(Model::RockBand, &rock_band_packet(0), now));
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
    let mut report = rock_band_packet(0);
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
            whammy: 255,
            ..Snapshot::default()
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
    let mut live = packet(1);
    let confirm = sample(Model::Live, &live);
    assert_eq!(menu.buttons(confirm.buttons, true), Cross as u16);
    live[0] = 0;
    live[4] = 0;
    let up = sample(Model::Live, &live);
    assert_eq!(menu.buttons(up.buttons, true), Left as u16);
}

#[test]
fn only_identified_slider_revisions_enable_touch() {
    assert_eq!(Model::identify(0x12ba, 0x100, 5), Some(Model::GuitarHero5));
    assert_eq!(Model::identify(0x1430, 0x474c, 0), Some(Model::WorldTour));
    for revision in [0, 0x108, 0xffff] {
        let model = Model::identify(0x12ba, 0x100, revision).unwrap();
        let mut player = Player::default();
        let now = Instant::now();
        for value in [0x80, 0x15, 0x30, 0xe0, 0xff] {
            let mut report = packet(0);
            report[6] = value;
            assert!(player.push(model, &report, now));
            assert_eq!(player.poll(now), Snapshot::default());
        }
    }
}

#[test]
fn rock_band_idle_keeps_the_pickup_without_bending_a_released_bar() {
    let now = Instant::now();
    let mut player = Player::default();
    let mut report = rock_band_packet(2 | 32);
    report[5] = 255;
    report[6] = 0xb0;
    assert!(player.push(Model::RockBand, &report, now));
    let held = player.poll(now);
    assert_eq!(
        held.route(held.buttons, true),
        (Cross as u16 | RightBumper as u16, Some(0xb2))
    );
    assert_eq!(held.route(held.buttons, false), (Cross as u16, None));
    assert_eq!(held.whammy, 255);
    for value in [0, 127, 127] {
        report[5] = value;
        report[6] = 127;
        assert!(player.push(Model::RockBand, &report, now));
        let idle = player.poll(now);
        assert_eq!(idle.whammy, 0);
        assert_eq!(idle.performance.pickup, Some(0xb2));
    }
}

#[test]
fn guitar_hero_tilt_has_hysteresis_and_pedal_edges_are_independent() {
    let mut report = [0u8; 28];
    report[3] = 31;
    let now = Instant::now();
    let mut player = Player::default();
    for (x, pedal) in [
        (0u16, false),
        (430, false),
        (451, true),
        (469, false),
        (470, false),
        (451, false),
        (384, false),
        (1023, false),
    ] {
        report[1] = if pedal { 32 } else { 0 };
        report[20..22].copy_from_slice(&x.to_le_bytes());
        assert!(player.push(Model::GuitarHero, &report, now));
    }
    let tilt = RightBumper as u16;
    for expected in [tilt, tilt | Select as u16, tilt, 0, tilt, 0] {
        let frame = player.poll(now);
        assert_eq!(frame.route(0, true), (expected, None));
        assert_eq!(frame.route(0, false), (0, None));
    }
}

#[test]
fn touch_requires_neutral_and_unknown_codes_release_without_strumming() {
    let now = Instant::now();
    for (model, code, expected) in [
        (
            Model::GuitarHero5,
            0xe0,
            Cross as u16 | Circle as u16 | Square as u16 | LeftBumper as u16,
        ),
        (Model::WorldTour, 0xe0, Square as u16 | LeftBumper as u16),
    ] {
        let mut player = Player::default();
        let mut report = packet(0);
        report[6] = code;
        assert!(player.push(model, &report, now));
        assert_eq!(player.poll(now), Snapshot::default());
        report[6] = 128;
        report[2] = 42;
        assert!(!player.push(model, &report, now));
        report[2] = 31;
        for (raw, buttons) in [
            (code, 0),
            (128, 0),
            (code, expected),
            (
                if model == Model::WorldTour {
                    0x70
                } else {
                    0x11
                },
                0,
            ),
        ] {
            report[6] = raw;
            assert!(player.push(model, &report, now));
            let frame = player.poll(now);
            assert_eq!(frame.buttons, 0);
            assert_eq!(frame.performance.buttons, buttons);
        }
    }
}
