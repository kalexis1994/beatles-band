use super::*;

#[test]
fn ten_native_steps_fade_in_and_out_in_one_sixth_of_a_second() {
    for fps in [24, 30, 60, 90, 120, 144, 165, 240] {
        let elapsed = 1.0 / f64::from(fps);
        let mut rising = 0.0_f64;
        let mut falling = 1.0_f64;
        for frame in 1..=fps {
            let step = fade_step(0.1, elapsed);
            rising = (rising + step).min(1.);
            falling = (falling - step).max(0.);
            let expected = (6. * f64::from(frame) * elapsed).min(1.);
            assert!((rising - expected).abs() < 1e-12, "{fps} fps");
            assert!((falling - (1. - expected)).abs() < 1e-12, "{fps} fps");
        }
    }
}

#[test]
fn irregular_updates_preserve_the_native_response_to_press_and_release() {
    for weight in [0.000001, 0.2, 0.5, 1.] {
        let mut reference = 0.;
        let mut actual = 0.;
        for target in [1., 0., 0.4] {
            for _ in 0..6 {
                reference += (target - reference) * weight;
            }
            for ms in [3, 15, 0, 25, 2, 48, 7] {
                actual += (target - actual) * smoothing_weight(weight, f64::from(ms) / 1000.);
            }
            assert!((reference - actual).abs() < 1e-12);
        }
    }
}

#[test]
fn pause_holds_the_value_and_discontinuities_use_one_guest_update() {
    for weight in [0., 0.2, 1.] {
        assert_eq!(smoothing_weight(weight, 0.), 0.);
        assert_eq!(fade_step(weight, 0.), 0.);
        for seconds in [1. / 60., -1., 0.251, f64::INFINITY, f64::NAN] {
            assert_eq!(smoothing_weight(weight, seconds), weight);
            assert_eq!(fade_step(weight, seconds), weight);
        }
    }
    assert_eq!(smoothing_weight(1.5, 0.01), 1.5);
    assert_eq!(smoothing_weight(-0.5, 0.01), -0.5);
}
