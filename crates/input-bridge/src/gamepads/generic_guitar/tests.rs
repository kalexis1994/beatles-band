use super::*;
use crate::guitar::Snapshot;
use input_prompts::controls::Button::*;

#[derive(Default)]
struct Input {
    buttons: u16,
    hat: u8,
    axes: [i16; 2],
}

impl Controls for Input {
    fn button(&self, index: u8) -> bool {
        self.buttons & (1 << index) != 0
    }
    fn axis(&self, index: u8) -> i16 {
        self.axes[usize::from(index)]
    }
    fn hat(&self, _: u8) -> u8 {
        self.hat
    }
}

const MAPPING: Mapping = Mapping {
    frets: [4, 0, 3, 1, 2],
    strum: Strum::Hat { hat: 0 },
    start: Some(7),
    select: Some(6),
    whammy: Some(Whammy {
        axis: 1,
        rest: 12000,
        full: -12000,
    }),
};

#[test]
fn all_chords_match_the_standard_buttons_with_a_permuted_neck() {
    let now = Instant::now();
    let mut player = Player::default();
    for chord in 0..32 {
        let mut expected = 0;
        let mut input = Input::default();
        for (index, button) in [Cross, Circle, Triangle, Square, LeftBumper]
            .into_iter()
            .enumerate()
        {
            if chord & (1 << index) != 0 {
                input.buttons |= 1 << MAPPING.frets[index];
                expected |= button as u16;
            }
        }
        MAPPING.sample(&input, &mut player, now);
        assert_eq!(player.poll(now).buttons, expected);
        assert_eq!(player.poll(now).buttons, expected);
    }
}

#[test]
fn strum_changes_survive_until_polled_and_whammy_is_clamped() {
    let now = Instant::now();
    let mut player = Player::default();
    let mut input = Input {
        buttons: 0xc0,
        hat: 3,
        axes: [0, i16::MAX],
    };
    MAPPING.sample(&input, &mut player, now);
    input.hat = 0;
    input.axes[1] = 0;
    MAPPING.sample(&input, &mut player, now);
    input.hat = 4;
    input.axes[1] = i16::MIN;
    MAPPING.sample(&input, &mut player, now);
    let buttons = Start as u16 | Select as u16;
    for (extra, whammy) in [(Up as u16 | Right as u16, 0), (0, 127), (Down as u16, 255)] {
        assert_eq!(
            player.poll(now),
            Snapshot {
                buttons: buttons | extra,
                whammy,
                ..Snapshot::default()
            }
        );
    }
}

#[test]
fn strumming_works_with_inverted_axes_or_two_switches() {
    let mut player = Player::default();
    let now = Instant::now();
    for (strum, buttons, value, expected) in [
        (Strum::Buttons { up: 5, down: 8 }, 32, 0, Up as u16),
        (Strum::Buttons { up: 5, down: 8 }, 288, 0, 0),
        (Strum::Buttons { up: 5, down: 8 }, 256, 0, Down as u16),
        (
            Strum::Axis {
                axis: 0,
                up_threshold: 100,
                down_threshold: -100,
            },
            0,
            99,
            0,
        ),
        (
            Strum::Axis {
                axis: 0,
                up_threshold: 100,
                down_threshold: -100,
            },
            0,
            100,
            Up as u16,
        ),
        (
            Strum::Axis {
                axis: 0,
                up_threshold: 100,
                down_threshold: -100,
            },
            0,
            -100,
            Down as u16,
        ),
    ] {
        let mapping = Mapping { strum, ..MAPPING };
        assert!(mapping.validate(9, 0, 2).is_ok());
        mapping.sample(
            &Input {
                buttons,
                axes: [value, 0],
                hat: 0,
            },
            &mut player,
            now,
        );
        assert_eq!(player.poll(now).buttons, expected);
    }
}

#[test]
fn reject_missing_controls_conflicts_and_invalid_calibration() {
    assert!(MAPPING.validate(8, 1, 2).is_ok());
    for (buttons, hats, axes) in [(7, 1, 2), (8, 0, 2), (8, 1, 1)] {
        assert!(MAPPING.validate(buttons, hats, axes).is_err());
    }
    for invalid in [
        Mapping {
            start: Some(4),
            ..MAPPING
        },
        Mapping {
            strum: Strum::Buttons { up: 5, down: 5 },
            ..MAPPING
        },
        Mapping {
            strum: Strum::Axis {
                axis: 0,
                up_threshold: 5,
                down_threshold: 10,
            },
            ..MAPPING
        },
        Mapping {
            strum: Strum::Axis {
                axis: 1,
                up_threshold: -5,
                down_threshold: 10,
            },
            ..MAPPING
        },
        Mapping {
            whammy: Some(Whammy {
                axis: 0,
                rest: 10,
                full: 10,
            }),
            ..MAPPING
        },
    ] {
        assert!(invalid.validate(9, 1, 2).is_err());
    }
}

#[test]
fn only_explicit_nonzero_guids_match_and_bad_files_are_rejected() {
    let entry = r#"{"guid":"ABABABABABABABABABABABABABABABAB","mapping":{"frets":[0,1,2,3,4],"strum":{"hat":0}}}"#;
    let profiles = Profiles::read(format!("[{entry}]").as_bytes()).unwrap();
    assert!(profiles.find([0xab; 16]).is_some());
    assert!(profiles.find([0xaa; 16]).is_none());
    for invalid in [
        format!("[{entry},{entry}]"),
        format!("[{entry}]").replace("AB", "00"),
        format!("[{entry}]").replace("AB", "Ë"),
        format!("[{entry}]").replace("0,1,2", "0,1"),
        format!("[{entry}]").replace("\"hat\":0", "\"hat\":0,\"down\":1"),
        " ".repeat(65536) + "[]",
    ] {
        assert!(Profiles::read(invalid.as_bytes()).is_err());
    }
}

use super::learning::{COUNT, Feedback, Learner};

fn gesture(learner: &mut Learner, input: Input) {
    learner.sample(&input);
    learner.sample(&Input::default());
}

fn learn_frets() -> Learner {
    let mut learner = Learner::new(&Input::default(), 9, 1, 2);
    learner.sample(&Input::default());
    for button in MAPPING.frets {
        gesture(
            &mut learner,
            Input {
                buttons: 1 << button,
                ..Default::default()
            },
        );
    }
    learner
}

#[test]
fn capture_requires_release_and_refuses_duplicate_or_simultaneous_frets() {
    let held = Input {
        buttons: 1,
        ..Default::default()
    };
    let mut learner = Learner::new(&held, 9, 1, 2);
    learner.sample(&held);
    learner.sample(&Input::default());
    assert_eq!(learner.progress.step, 0);
    learner.sample(&held);
    learner.sample(&held);
    assert_eq!(learner.progress.feedback, Feedback::Release);
    learner.sample(&Input::default());
    assert_eq!(learner.progress.step, 1);
    gesture(&mut learner, held);
    assert_eq!(learner.progress.feedback, Feedback::Duplicate);
    gesture(
        &mut learner,
        Input {
            buttons: 6,
            ..Default::default()
        },
    );
    assert_eq!(learner.progress.feedback, Feedback::Invalid);
    learner.skip(1);
    assert_eq!(learner.progress.step, 1);
    assert_eq!(learner.progress.mapping(), None);
}

#[test]
fn learning_rejects_mixed_strums_and_keeps_inverted_whammy_peak() {
    let mut learner = learn_frets();
    gesture(
        &mut learner,
        Input {
            hat: 1,
            ..Default::default()
        },
    );
    gesture(
        &mut learner,
        Input {
            buttons: 1 << 6,
            ..Default::default()
        },
    );
    assert_eq!(learner.progress.feedback, Feedback::Invalid);
    gesture(
        &mut learner,
        Input {
            hat: 4,
            ..Default::default()
        },
    );
    for button in [7, 6] {
        gesture(
            &mut learner,
            Input {
                buttons: 1 << button,
                ..Default::default()
            },
        );
    }
    for value in [-500, -9000, -30000, -14000, 0] {
        learner.sample(&Input {
            axes: [0, value],
            ..Default::default()
        });
    }
    assert_eq!(learner.progress.step, COUNT);
    assert_eq!(
        learner.progress.mapping(),
        Some(Mapping {
            whammy: Some(Whammy {
                axis: 1,
                rest: 0,
                full: -30000
            }),
            ..MAPPING
        })
    );
}

#[test]
fn strum_learning_accepts_both_switches_and_centered_axes_and_skips_only_current_optional_step() {
    for switches in [true, false] {
        let mut learner = learn_frets();
        for (button, value) in [(5, 30000), (8, -32000)] {
            gesture(
                &mut learner,
                if switches {
                    Input {
                        buttons: 1 << button,
                        ..Default::default()
                    }
                } else {
                    Input {
                        axes: [value, 0],
                        ..Default::default()
                    }
                },
            );
        }
        learner.skip(7);
        learner.skip(7);
        assert_eq!(learner.progress.step, 8);
        learner.skip(8);
        learner.skip(9);
        let expected = if switches {
            Strum::Buttons { up: 5, down: 8 }
        } else {
            Strum::Axis {
                axis: 0,
                up_threshold: 15000,
                down_threshold: -16000,
            }
        };
        assert_eq!(
            learner.progress.mapping(),
            Some(Mapping {
                strum: expected,
                start: None,
                select: None,
                whammy: None,
                ..MAPPING
            })
        );
    }
}

#[test]
fn saving_and_removing_one_layout_preserves_other_layouts_and_unreadable_files() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("guitars.json");
    Profiles::save(&path, [1; 16], Some(MAPPING)).unwrap();
    Profiles::save(&path, [2; 16], Some(MAPPING)).unwrap();
    Profiles::save(&path, [1; 16], None).unwrap();
    let profiles = Profiles::read(std::fs::File::open(&path).unwrap()).unwrap();
    assert_eq!(profiles.find([1; 16]), None);
    assert_eq!(profiles.find([2; 16]), Some(MAPPING));
    std::fs::write(&path, b"invalid").unwrap();
    assert!(Profiles::save(&path, [1; 16], Some(MAPPING)).is_err());
    assert_eq!(std::fs::read(path).unwrap(), b"invalid");
}
