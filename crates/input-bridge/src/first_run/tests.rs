use super::*;
use profile::Profile;

#[test]
fn language_arrows_follow_their_buttons_and_need_both_projections() {
    let mut setup = Setup {
        pending: true,
        ..Default::default()
    };
    setup.observe(Observation::Title(*b"eng\0"));
    for x in [0.25, 0.4] {
        let left = Bounds::between([x - 0.01, 0.3], [x + 0.01, 0.34]);
        let right = Bounds::between([x + 0.19, 0.3], [x + 0.21, 0.34]);
        setup.present(vec![
            (Control::Previous, left),
            (Control::LanguageValue, right),
        ]);
        assert!(setup.field().is_none());
        setup.present(vec![(Control::Previous, left), (Control::Next, right)]);
        let svg = setup.field().unwrap().svg(1664, 1024, 128, 32);
        assert_eq!(svg.matches("<path").count(), 2);
        assert!(svg.contains(&format!("translate({} ", (x * 1920.).round())));
        let initial = setup.view().unwrap().language;
        for at in [x, x + 0.2] {
            assert!(setup.pointer(at, 0.32, 1));
            assert!(setup.pointer(at, 0.32, 2));
            assert_eq!(setup.view().unwrap().language == initial, at != x);
        }
    }
}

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
    assert!(setup.view().unwrap().editing_name());
    setup.form.as_mut().unwrap().append('É');
    setup.key(13);
    assert!(!setup.submit);
    setup.key(40);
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
    for button in [Button::Down, Button::Cross] {
        assert!(setup.controller(1, button as u16));
        assert!(setup.controller(1, button as u16));
        assert!(setup.controller(1, 0));
    }
    assert!(setup.view().unwrap().editing_name());
    setup.form.as_mut().unwrap().append('Q');
    setup.controller(1, Button::Cross as u16);
    assert!(!setup.view().unwrap().editing_name());
    assert!(!setup.submit);
    setup.controller(1, Button::Start as u16);
    assert_eq!(setup.view().unwrap().name(), "Q");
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
    form.activate(Control::Name);
    assert!(form.lines().iter().any(|line| line.text == "Á|"));
    assert!(
        form.lines()
            .iter()
            .zip(&profile)
            .all(|(a, b)| (a.column, a.row, a.action) == (b.column, b.row, b.action))
    );
    assert_eq!(form.lines().len(), profile.len());
    form.append('2');
    assert_eq!(form.name(), "Á2");
    assert_eq!(form.lines().iter().filter(|line| line.focused).count(), 2);
    form.navigate(Button::Circle as u16);
    assert_eq!(form.focus, Control::Name);
    assert_eq!(form.name(), "Á");
    assert!(form.draft.is_none());
    form.activate(Control::Name);
    form.append('3');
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

#[test]
fn replacing_the_offline_name_keeps_existing_np_reads_alive() {
    let names = profile::PlayerName::default();
    names.replace(c"luna".to_owned());
    let first = names.snapshot().unwrap();
    names.replace(c"María".to_owned());
    assert_eq!(first.as_c_str(), c"luna");
    assert_eq!(names.snapshot().unwrap().as_c_str(), c"María");
}

#[test]
fn profile_keys_change_the_prompt_source_only_on_press() {
    use input_prompts::controls::Device;
    let mut input = crate::Input::default();
    input.setup.open_settings(*b"esl\0", "Luna");
    input.setup.present(Vec::new());
    assert!(input.setup.controller(1, Button::Down as u16));
    input.controls.active = Device::DualSense;
    assert!(input.key(40, false));
    assert_eq!(input.prompt_device(), Device::DualSense);
    assert!(input.key(40, true));
    assert_eq!(input.prompt_device(), Device::Keyboard);
}

#[test]
fn player_settings_share_the_editor_without_stealing_instrument_input() {
    let mut setup = Setup::default();
    setup.open_settings(*b"esl\0", "Luna");
    setup.present(Vec::new());
    assert!(setup.view().is_none());
    assert!(!setup.controller(1, Button::Right as u16));
    assert!(setup.controller(1, Button::Down as u16));
    let view = setup.view().unwrap();
    assert_eq!(view.name(), "Luna");
    assert!(
        view.lines()
            .iter()
            .any(|line| line.text == "GUARDAR CAMBIOS")
    );
    assert!(setup.controller(1, Button::Right as u16));
    assert_eq!(setup.view().unwrap().language, Language::French);
    assert!(setup.controller(1, Button::Down as u16));
    assert!(setup.controller(1, Button::Cross as u16));
    assert!(setup.view().unwrap().editing_name());
    setup.key(8);
    setup.key(27);
    assert_eq!(setup.view().unwrap().name(), "Luna");
    assert!(!setup.leave);
    setup.key(27);
    assert!(setup.leave);
    assert!(!setup.submit);
    setup.hide();
    assert!(setup.candidate().is_none());
}

#[test]
fn editing_unicode_keeps_the_caret_on_character_boundaries() {
    let mut view = View::settings(Language::Spanish, "Ána");
    view.activate(Control::NameValue);
    view.navigate(Button::Left as u16);
    view.erase();
    view.append('ñ');
    assert_eq!(view.name(), "Áña");
    assert!(view.lines().iter().any(|line| line.text == "Áñ|a"));
    view.navigate(Button::Left as u16);
    view.erase();
    view.erase();
    assert_eq!(view.name(), "ña");
    view.navigate(Button::Right as u16);
    view.erase();
    assert_eq!(view.name(), "a");
    view.activate(Control::Cancel);
    assert_eq!(view.name(), "Ána");
}
