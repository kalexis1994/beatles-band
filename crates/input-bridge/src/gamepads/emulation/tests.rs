use super::{Model::*, *};
use input_prompts::controls::Button::*;

const MODELS: [Model; 7] = [
    RockBand,
    GuitarHero,
    GuitarHero5,
    WorldTour,
    Live,
    Mustang,
    Squier,
];

#[cfg(feature = "song-benchmark")]
#[test]
fn menu_commands_use_the_first_receivers_green_and_red_frets() {
    assert_eq!(menu_frets(false), *b"12");
    assert_eq!(menu_frets(true), *b"QW");
}

#[test]
fn configuration_is_opt_in_ordered_and_rejects_partial_setups() {
    assert!(configuration("").unwrap().is_empty());
    assert_eq!(configuration("live, squier").unwrap(), [Live, Squier]);
    assert_eq!(configuration("mustang,mustang").unwrap(), [Mustang; 2]);
    assert_eq!(
        configuration("rock-band,guitar-hero").unwrap(),
        [RockBand, GuitarHero5]
    );
    for invalid in ["unknown", "live,", "live,mustang,rock-band", "live,unknown"] {
        assert!(configuration(invalid).is_err());
    }
    assert!(Receiver::new(2, Live).is_none());
}

#[test]
fn every_model_can_hold_and_release_every_five_color_chord_on_both_ports() {
    let now = Instant::now();
    for model in MODELS {
        for port in 0..2 {
            let keys = match (model, port) {
                (Live, 0) => b"QWE12",
                (Live, _) => b"ZXCAS",
                (_, 0) => b"12345",
                _ => b"ZXCVB",
            };
            let mut guitar = Receiver::new(port, model).unwrap();
            for mask in 0..32 {
                let mut expected = 0;
                for (i, button) in [Cross, Circle, Triangle, Square, LeftBumper]
                    .into_iter()
                    .enumerate()
                {
                    if mask & (1 << i) == 0 {
                        continue;
                    }
                    assert!(guitar.key(keys[i].into(), true, now));
                    expected |= button as u16;
                    assert_eq!(guitar.poll(now).buttons, expected);
                }
                assert_eq!(guitar.poll(now).buttons, expected);
                for key in keys {
                    assert!(guitar.key((*key).into(), false, now));
                    guitar.poll(now);
                }
                assert_eq!(guitar.latest(), Snapshot::default());
            }
        }
    }
}

#[test]
fn pro_picks_are_independent_pulses_even_when_the_same_string_is_repeated() {
    for model in [Mustang, Squier] {
        let mut guitar = Receiver::new(0, model).unwrap();
        let now = Instant::now();
        for key in *b"QWERTY" {
            for direction in [Down, Up] {
                assert!(guitar.key(key.into(), true, now));
                assert_eq!(guitar.poll(now).buttons, direction as u16);
                assert!(guitar.key(key.into(), true, now));
                assert_eq!(guitar.poll(now), Snapshot::default());
                assert!(guitar.key(key.into(), false, now));
            }
        }
    }
}

#[test]
fn two_players_never_share_keys_and_focus_loss_drops_the_entire_queue() {
    let now = Instant::now();
    for first in MODELS {
        for second in MODELS {
            let mut a = Receiver::new(0, first).unwrap();
            let mut b = Receiver::new(1, second).unwrap();
            for key in 0..=255 {
                let a_pressed = a.key(key, true, now);
                let b_pressed = b.key(key, true, now);
                assert!(!(a_pressed && b_pressed), "{first:?} {second:?} {key}");
            }
            for receiver in [&mut a, &mut b] {
                assert!(receiver.latest().start());
                receiver.clear();
                assert_eq!(receiver.poll(now), Snapshot::default());
                assert_eq!(receiver.latest(), Snapshot::default());
            }
        }
    }
}

#[test]
fn live_and_five_fret_strum_and_whammy_keep_the_chord_intact() {
    for model in [RockBand, GuitarHero, Live] {
        let now = Instant::now();
        let mut guitar = Receiver::new(0, model).unwrap();
        let green = if model == Live { b'Q' } else { b'1' };
        assert!(guitar.key(green.into(), true, now));
        assert!(guitar.key(b'R'.into(), true, now));
        assert_eq!(
            guitar.poll(now),
            Snapshot {
                buttons: Cross as u16,
                whammy: 255,
                ..Snapshot::default()
            }
        );
        for (key, direction) in [(38, Up), (40, Down)] {
            assert!(guitar.key(key, true, now));
            assert!(guitar.key(key, false, now));
            assert_eq!(guitar.poll(now).buttons, Cross as u16 | direction as u16);
            assert_eq!(guitar.poll(now).buttons, Cross as u16);
        }
        assert!(guitar.key(b'R'.into(), false, now));
        assert_eq!(guitar.poll(now).whammy, 0);
    }
}

#[test]
fn licensed_packets_follow_receiver_wire_order() {
    let now = Instant::now();
    for (model, neck, hat, whammy, slider) in [
        (RockBand, 0x6a, 8, 128, 0x19),
        (GuitarHero5, 0x21, 31, 192, 0x15),
        (WorldTour, 0x21, 31, 192, 0x18),
    ] {
        let mut guitar = Receiver::new(0, model).unwrap();
        for key in *b"3Q678" {
            assert!(guitar.key(key.into(), true, now));
        }
        let report = guitar.controls.report(model);
        assert_eq!(&report[..7], &[neck, 0, hat, 128, 128, whammy, slider]);
        if model != RockBand {
            assert_eq!(&report[19..21], &[0x80, 1]);
            assert_eq!(&report[7..13], &[255, 0, 0, 0, 0, 0]);
        }
        let frame = guitar.latest();
        assert_eq!(frame.whammy, 128);
        let chord = Cross as u16 | Triangle as u16 | RightBumper as u16;
        let extra = if model == RockBand {
            LeftTrigger
        } else {
            Select
        };
        assert_eq!(frame.route(frame.buttons, true).0, chord | extra as u16);
    }
}

#[test]
fn second_banks_preserve_normal_frets_for_every_touch_combination() {
    let now = Instant::now();
    for model in [RockBand, GuitarHero5, WorldTour] {
        for (port, bank, green) in [(0, b"QWEYU", b'1'), (1, b"ASDFG", b'Z')] {
            for mask in 0u8..32 {
                let mut guitar = Receiver::new(port, model).unwrap();
                assert!(guitar.key(green.into(), true, now));
                let mut extra = 0;
                for (i, button) in [Cross, Circle, Triangle, Square, LeftBumper]
                    .into_iter()
                    .enumerate()
                {
                    if mask & (1 << i) != 0 {
                        assert!(guitar.key(bank[i].into(), true, now));
                        extra |= button as u16;
                    }
                }
                if model == RockBand && mask != 0 {
                    extra |= LeftTrigger as u16;
                }
                if model == WorldTour && !matches!(mask, 1 | 2 | 3 | 4 | 6 | 8 | 12 | 16 | 24) {
                    extra = 0;
                }
                let frame = guitar.latest();
                assert_eq!(
                    frame.route(frame.buttons, true).0,
                    Cross as u16 | extra,
                    "{model:?} {mask}"
                );
                if model != RockBand {
                    assert_eq!(frame.route(frame.buttons, false).0, Cross as u16);
                }
                for key in bank {
                    assert!(guitar.key((*key).into(), false, now));
                }
                let frame = guitar.latest();
                assert_eq!(frame.route(frame.buttons, true).0, Cross as u16);
            }
        }
    }
}

#[test]
fn selector_advances_once_per_press_and_never_crosses_ports() {
    let mut first = Receiver::new(0, RockBand).unwrap();
    let mut second = Receiver::new(1, RockBand).unwrap();
    let now = Instant::now();
    assert!(second.key(b'9'.into(), true, now));
    for pickup in [25, 76, 150, 178, 229, 25] {
        for down in [true, true, false] {
            assert!(first.key(b'7'.into(), down, now));
            assert_eq!(first.poll(now).route(0, true), (0, Some(pickup)));
            assert_eq!(second.poll(now).route(0, true), (0, Some(25)));
        }
    }
    first.clear();
    assert_eq!(first.poll(now), Snapshot::default());
}
