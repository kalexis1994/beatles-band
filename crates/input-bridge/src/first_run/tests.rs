use super::*;
use profile::Profile;

#[test]
fn title_inherits_the_game_locale_and_waits_for_explicit_confirmation() {
    let mut setup = Setup {
        pending: true,
        ..Setup::default()
    };
    for other in [
        Observation::Unavailable,
        Observation::Intro,
        Observation::Transition,
    ] {
        setup.observe(other);
        assert!(setup.view().is_none());
    }
    setup.observe(Observation::Title(*b"esl\0"));
    assert!(setup.view().is_none());
    assert!(!setup.controller(1, Button::Start as u16));
    assert!(setup.present(Vec::new()));
    assert!(setup.controller(1, Button::Start as u16));
    assert!(!setup.submit);
    assert_eq!(setup.view().unwrap().language, Language::Spanish);
    setup.key(39);
    setup.key(13);
    setup.key(13);
    assert!(!setup.submit);
    setup.observe(Observation::Title(*b"esl\0"));
    assert!(!setup.present(Vec::new()));
    assert_eq!(setup.view().unwrap().language, Language::French);
    setup.form.as_mut().unwrap().append('É');
    setup.key(13);
    assert!(setup.submit);
    setup.fail(Notice::WriteFailed);
    assert!(!setup.submit);
    assert_eq!(setup.view().unwrap().name(), "É");
    setup.hide();
    assert!(setup.view().is_none());
    let mut returning = Setup::default();
    returning.observe(Observation::Title(*b"eng\0"));
    assert!(returning.candidate().is_none());
}

#[test]
fn controller_can_enter_a_name_without_repeating_a_held_button() {
    let mut setup = Setup {
        pending: true,
        ..Setup::default()
    };
    setup.observe(Observation::Title(*b"eng\0"));
    setup.present(Vec::new());
    for button in [
        Button::Down,
        Button::Cross,
        Button::Cross,
        Button::Right,
        Button::Cross,
        Button::Start,
        Button::Start,
    ] {
        assert!(setup.controller(1, button as u16));
        assert!(setup.controller(1, button as u16));
        assert!(setup.controller(1, 0));
    }
    assert_eq!(setup.view().unwrap().name(), "Qw");
    assert!(setup.submit);
}

#[test]
fn utf8_names_fit_the_native_field_and_delete_whole_characters() {
    let mut form = View::new(Language::Italian);
    for c in "12345678901234ñó".chars() {
        form.append(c);
    }
    assert_eq!(form.name(), "12345678901234ñ");
    form.erase();
    assert_eq!(form.name(), "12345678901234");
    assert!(form.profile().valid());
}

#[test]
fn profile_round_trip_rejects_incomplete_or_invalid_settings() -> io::Result<()> {
    let path = env::temp_dir().join(format!("band-test-profile-{}.json", std::process::id()));
    let mut profile = Profile {
        player_name: "María José".into(),
        language: Language::German,
    };
    profile.save(&path)?;
    assert_eq!(Profile::load(&path)?, profile);
    for invalid in ["  ", "NAME\0", "a<b>", "12345678901234567"] {
        profile.player_name = invalid.into();
        assert!(profile.save(&path).is_err());
    }
    assert_eq!(Profile::load(&path)?.player_name, "María José");
    for bytes in [
        b"{}".as_slice(),
        br#"{"language":"zz","player_name":"test"}"#,
        &[b' '; 4097],
    ] {
        std::fs::write(&path, bytes)?;
        assert!(Profile::load(&path).is_err());
    }
    std::fs::remove_file(path)
}

#[test]
fn each_supported_language_maps_back_to_its_game_symbol() {
    let mut current = Language::English;
    for code in ["en", "es", "fr", "de", "it"] {
        assert_eq!(current.code().to_bytes(), code.as_bytes());
        assert_eq!(Language::from_symbol(current.symbol()), current);
        current = current.cycle(true);
    }
    assert_eq!(current, Language::English);
    assert_eq!(current.cycle(false), Language::Italian);
    assert_eq!(Language::from_symbol(*b"xxx\0"), Language::English);
}

#[test]
fn editor_is_requested_explicitly_and_cancel_restores_the_name() {
    let mut form = View::new(Language::Spanish);
    form.append('Á');
    let profile = form.lines();
    assert!(profile.iter().any(|line| line.text == "PERFIL DE JUGADOR"));
    assert!(
        !profile
            .iter()
            .any(|line| matches!(line.action, Some(Control::Key(_))))
    );
    form.activate(Control::Name);
    form.activate(Control::Key(1));
    assert_eq!(form.name(), "Á2");
    assert_eq!(form.lines().iter().filter(|line| line.focused).count(), 1);
    form.navigate(Button::Circle as u16);
    assert_eq!(form.focus, Control::Name);
    assert_eq!(form.name(), "Á");
    assert!(form.draft.is_none());
    form.activate(Control::Name);
    form.activate(Control::Key(2));
    assert!(!form.navigate(Button::Start as u16));
    assert_eq!(form.name(), "Á3");
    assert_eq!(form.focus, Control::Name);
}

#[test]
fn a_held_pointer_cannot_activate_a_replaced_page() {
    let mut setup = Setup {
        pending: true,
        ..Setup::default()
    };
    setup.observe(Observation::Title(*b"eng\0"));
    let bounds = Bounds::between([0.2, 0.3], [0.5, 0.4]);
    setup.present(vec![(Control::Name, bounds)]);
    assert!(setup.pointer(0.3, 0.35, 1));
    setup.present(vec![(Control::Next, bounds)]);
    setup.present(vec![(Control::Name, bounds)]);
    assert!(setup.pointer(0.3, 0.35, 2));
    assert!(setup.view().unwrap().draft.is_none());
    assert!(setup.pointer(0.3, 0.35, 1));
    assert!(setup.pointer(0.3, 0.35, 2));
    assert!(setup.view().unwrap().draft.is_some());
    setup.hide();
    assert!(!setup.pointer(0.3, 0.35, 1));
}
