use super::*;

#[test]
fn enter_skips_the_logos_without_queueing_a_title_confirmation() {
    let mut input = crate::Input::default();
    assert!(!input.intro.logos(false));
    assert!(input.key(13, true));
    assert!(input.intro.logos(false));
    input.intro.observe(Observation::Title(*b"esl\0"), false);
    input.key(13, false);
    assert_eq!(input.controls.read(0), 0);
    assert!(input.key(13, true));
    assert_eq!(input.controls.read(0), Button::Cross as u16);
}

#[test]
fn a_held_start_cannot_confirm_the_title_until_released_on_that_pad() {
    let mut intro = Sequence::default();
    let start = Button::Start as u16;
    let other = Button::Square as u16;
    intro.observe(Observation::Intro, false);
    assert_eq!(intro.filter_start(1, start | other), other);
    assert!(intro.skip_media);
    intro.observe(Observation::Title(*b"eng\0"), false);
    assert_eq!(intro.filter_start(1, start), 0);
    assert_eq!(intro.filter_start(2, start), start);
    assert_eq!(intro.filter_start(1, other), other);
    assert_eq!(intro.filter_start(1, start), start);
}

#[test]
fn manual_skip_stops_at_title_and_does_not_rewrite_the_setting() {
    let mut intro = Sequence::default();
    assert!(!intro.skip_once());
    assert!(!intro.logos(false));
    assert!(intro.skip_once());
    assert!(intro.logos(false));
    intro.observe(Observation::Intro, false);
    let now = Instant::now();
    assert_eq!(intro.report(now), Some(Button::Start as u16));
    intro.observe(Observation::Title(*b"esl\0"), false);
    assert_eq!(intro.report(now), Some(0));
    assert_eq!(intro.report(now), None);
    assert!(!intro.skip_once());
    assert!(!intro.settings.skip_intro && !intro.changed);
}

#[test]
fn direct_boot_confirms_only_recognized_steps_and_releases_between_them() {
    let now = Instant::now();
    for (saved, resume) in [(true, false), (false, true)] {
        let mut intro = Sequence::new(Preferences { skip_intro: saved }, true, resume);
        assert!(intro.logos(false));
        for (screen, notice, button) in [
            (Observation::Intro, false, Button::Start),
            (Observation::Title(*b"eng\0"), false, Button::Start),
            (Observation::Outside, true, Button::Cross),
        ] {
            intro.observe(screen, notice);
            assert_eq!(intro.report(now), Some(button as u16));
            assert_eq!(intro.report(now), Some(0));
            assert_eq!(intro.report(now), Some(0));
            intro.observe(Observation::Transition, false);
            assert_eq!(intro.report(now), None);
            intro.observe(Observation::Outside, false);
            assert_eq!(intro.report(now), None);
        }
        intro.observe(Observation::MainMenu, false);
        for screen in [
            Observation::Intro,
            Observation::Title(*b"eng\0"),
            Observation::Outside,
        ] {
            intro.observe(screen, true);
            assert_eq!(intro.report(now), None);
            assert!(!intro.skip_once());
        }
    }
}

#[test]
fn missing_profile_preserves_setup_and_the_save_notice() {
    let mut intro = Sequence::new(Preferences { skip_intro: true }, false, true);
    assert!(!intro.logos(false));
    assert!(intro.logos(true));
    intro.observe(Observation::Title(*b"ita\0"), false);
    assert_eq!(intro.report(Instant::now()), None);
    intro.observe(Observation::Outside, true);
    assert_eq!(intro.report(Instant::now()), None);
    assert!(!intro.awaiting_notice());
}
