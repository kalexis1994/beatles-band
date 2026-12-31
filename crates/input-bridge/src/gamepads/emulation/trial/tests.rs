use super::*;
use input_prompts::controls::Button::*;
use std::time::Duration;

#[test]
fn note_watcher_cannot_arm_rewind_or_reactivate_the_trial() {
    let clock = AtomicU32::new(OFF);
    advance(&clock, 100.);
    assert_eq!(clock.load(Ordering::Relaxed), OFF);
    clock.store(WAITING, Ordering::Relaxed);
    for time in [f64::NAN, -1., f64::INFINITY, f64::from(WAITING)] {
        advance(&clock, time);
        assert_eq!(clock.load(Ordering::Relaxed), WAITING);
    }
    for time in [0., 43.5, 43.5, 41., 0.] {
        advance(&clock, time);
    }
    assert_eq!(clock.load(Ordering::Relaxed), 43);
}

#[test]
fn all_receivers_deliver_the_same_frets_and_strum_edges_for_a_full_song() {
    use Model::*;
    for model in [
        RockBand,
        GuitarHero,
        GuitarHero5,
        WorldTour,
        Live,
        Mustang,
        Squier,
    ] {
        let mut receiver = Receiver::new(0, model).unwrap();
        let start = Instant::now();
        let mut edges = 0;
        let mut strumming = false;
        // A frame rate that does not divide the cycle, including duplicate polls.
        for ms in (0..180_000u32).step_by(17) {
            let now = start + Duration::from_millis(ms.into());
            for _ in 0..2 {
                receiver.drive_at(now, ms);
                let buttons = receiver.player.poll(now).buttons;
                receiver.trial.observe(buttons);
                let direction = buttons & (Down as u16 | Up as u16);
                if direction != 0 && !strumming {
                    let color = [
                        Cross, Circle, Triangle, Square, LeftBumper, Triangle, Circle, Cross,
                        Triangle, Circle,
                    ][edges % 10];
                    let expected = [Down, Up][edges % 2];
                    assert_eq!(buttons, color as u16 | expected as u16, "{model:?} at {ms}");
                    edges += 1;
                }
                strumming = direction != 0;
            }
        }
        assert_eq!(edges, 1000);
        assert_eq!(receiver.trial.sent, 1000);
        assert_eq!(receiver.trial.received, 1000);
    }
}

#[test]
fn leaving_gameplay_discards_queued_frets_and_picks_even_before_the_first_strum() {
    for time in [0, 50, 120] {
        let mut receiver = Receiver::new(0, Model::Mustang).unwrap();
        let now = Instant::now();
        receiver.drive_at(now, WAITING);
        assert_eq!(receiver.player.poll(now).buttons, 0);
        receiver.drive_at(now, time);
        assert_ne!(receiver.latest().buttons, 0);
        receiver.drive_at(now, OFF);
        assert_eq!(receiver.player.poll(now).buttons, 0);
        assert_eq!(receiver.trial.sent, 0);
    }
}

#[test]
fn sweep_exercises_live_rows_and_all_six_pro_strings() {
    assert_eq!(stroke(Model::Live, STEP_MS * 2).unwrap().fret, b'E');
    assert_eq!(stroke(Model::Live, STEP_MS * 3).unwrap().fret, b'1');
    for model in [Model::Mustang, Model::Squier] {
        for (i, pick) in b"QWERTY".iter().enumerate() {
            assert_eq!(
                stroke(model, STEP_MS * i as u32 + 40).unwrap().pick,
                Some(*pick)
            );
        }
    }
}
