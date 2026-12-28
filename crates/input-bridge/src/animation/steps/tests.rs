use super::*;

fn film(seconds: f64) -> Sample {
    Sample {
        seconds,
        cadence: Cadence::Film,
    }
}

#[test]
fn a_minute_of_motion_has_the_same_step_count_at_every_render_rate() {
    for fps in [24, 30, 50, 60, 72, 90, 120, 144, 165, 240] {
        for cadence in [Cadence::Full, Cadence::Film] {
            let mut clocks = AnimationClocks::default();
            for effect in [Effect::Camera, Effect::Strand, Effect::Flare] {
                let object = 123;
                let sample = |frame| Sample {
                    seconds: f64::from(frame) / f64::from(fps),
                    cadence,
                };
                assert_eq!(clocks.advance(effect, object, sample(0)), 1);
                let steps: u32 = (1..=fps * 60)
                    .map(|frame| clocks.advance(effect, object, sample(frame)))
                    .sum();
                assert_eq!(steps, 60 * cadence.hz() as u32, "{fps} fps");
            }
        }
    }
}

#[test]
fn irregular_calls_keep_fractional_time_and_repeated_draws_hold_the_pose() {
    let mut clocks = AnimationClocks::default();
    let mut time_ms = 0;
    let mut steps = 0;
    for duration in [4, 7, 11, 20, 58].into_iter().cycle().take(500) {
        let sample = film(f64::from(time_ms) * 0.001);
        steps += clocks.advance(Effect::Camera, 12, sample);
        assert_eq!(clocks.advance(Effect::Camera, 12, sample), 0);
        assert_eq!(steps, 1 + (time_ms * 30 + 500) / 1000);
        time_ms += duration;
    }
}

#[test]
fn stalls_restarts_and_scene_changes_do_not_build_up_debt() {
    let mut clocks = AnimationClocks::default();
    let mut poll = |seconds| clocks.advance(Effect::Strand, 1, film(seconds));
    assert_eq!(poll(1.), 1);
    assert_eq!(poll(1.2), 4);
    assert_eq!(poll(1.201), 0);
    assert_eq!(poll(10.), 1);
    assert_eq!(poll(0.), 1);
    assert_eq!(clocks.advance(Effect::Strand, 2, film(0.)), 1);
    clocks.clear();
    assert_eq!(clocks.advance(Effect::Strand, 1, film(0.)), 1);
}

#[test]
fn switching_render_modes_starts_a_new_step_without_carrying_time() {
    let mut clocks = AnimationClocks::default();
    let mut update = |sample| clocks.advance(Effect::Camera, 12, sample);
    assert_eq!(update(film(0.)), 1);
    assert_eq!(update(film(0.016)), 0);
    let full = |seconds| Sample {
        seconds,
        cadence: Cadence::Full,
    };
    assert_eq!(update(full(0.12)), 1);
    assert_eq!(update(full(0.121)), 0);
    assert_eq!(update(full(0.17)), 3);
    assert_eq!(update(film(0.25)), 1);
}

#[test]
fn a_busy_scene_preserves_existing_objects_and_reclaims_inactive_ones() {
    let mut clocks = AnimationClocks::default();
    for id in 0..MAX_OBJECTS as u32 {
        assert_eq!(clocks.advance(Effect::Flare, id, film(0.)), 1);
    }
    assert_eq!(clocks.advance(Effect::Camera, 1, film(0.)), 1);
    assert_eq!(clocks.advance(Effect::Flare, 1, film(0.)), 0);
    assert_eq!(clocks.advance(Effect::Camera, 1, film(1.)), 1);
    assert_eq!(clocks.advance(Effect::Camera, 1, film(1.)), 0);
}

#[test]
fn visibility_changes_retain_native_bounds_and_resets() {
    assert_eq!(fade(3, 4, 7, 0), 3);
    assert_eq!(fade(3, 2, 7, 0), 3);
    assert_eq!(fade(6, 7, 7, 4), 7);
    assert_eq!(fade(2, 1, 7, 4), 0);
    assert_eq!(fade(5, 0, 7, 0), 0);
    assert_eq!(fade(0, 6, 6, 2), 6);
    assert_eq!(fade(4, 4, 7, 2), 4);
}
