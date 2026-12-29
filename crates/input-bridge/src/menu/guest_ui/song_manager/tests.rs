use super::*;
use crate::menu::layout::{Bounds, Target};

fn review() -> Dialog {
    Dialog::details(
        &song_library::Song {
            id: 42,
            key: "sample".into(),
            chart_title_id: Some("BLUS12345".into()),
            title: "A & B <C>".into(),
            album: "Demo".into(),
            year: Some(1969),
            vocal_parts: Some(2),
            ranks: Default::default(),
            cover: None,
            duration_ms: Some(149_000),
        },
        Status::Review,
    )
}

#[test]
fn native_identity_survives_movement_but_rejects_foreign_owner_and_token() {
    let mut bytes = vec![0; 0x900];
    for (address, value) in [
        (0x100, 0xac3440u32),
        (0x118, 0x200),
        (0x130, 0x700),
        (0x704, 0x800),
        (0x800, super::super::PANEL_DIRECTORY),
        (0x300, 0xac7300),
        (0x4f8, 0xac745c),
        (0x504, 0x4f8),
        (0x514, 0x800),
        (0x510, 0x600),
        (0x460, 0x680),
    ] {
        bytes[address..address + 4].copy_from_slice(&value.to_be_bytes());
    }
    bytes[0x304] = 1;
    bytes[0x200..0x20c].copy_from_slice(b"main_screen\0");
    bytes[0x600..0x60e].copy_from_slice(b"button_06.btn\0");
    bytes[0x680..0x68c].copy_from_slice(b"music_store\0");
    let mut layout = Layout {
        screen: 0x100,
        directory: 0x800,
        ..Default::default()
    };
    layout.rows.push(Target {
        id: 0x300,
        bounds: Bounds::between([0.; 2], [1.; 2]),
        action: None,
        anchor: [0.; 3],
        scale: [1.; 2],
    });
    let read = |layout: &Layout, bytes: &[u8]| {
        binding(
            &Memory(&|address, output| {
                let start = address as usize;
                output.copy_from_slice(&bytes[start..start + output.len()]);
                true
            }),
            layout,
            *b"eng\0",
        )
        .map(|b| b.button)
    };
    let during_transition = |bytes: &[u8]| {
        let copy = |address, out: &mut [u8]| {
            match address {
                super::super::BAND_UI => {
                    out[..4].copy_from_slice(&super::super::BAND_UI_VTABLE.to_be_bytes());
                    out[4..8].copy_from_slice(&1u32.to_be_bytes());
                    out[0x20..0x24].copy_from_slice(&0x100u32.to_be_bytes());
                }
                super::super::locale::LANGUAGE => out.copy_from_slice(&0x750u32.to_be_bytes()),
                0x750 => out.copy_from_slice(b"esl\0"),
                _ => out.copy_from_slice(&bytes[address as usize..][..out.len()]),
            }
            true
        };
        let memory = Memory(&copy);
        assert!(super::super::active_screen(&memory).is_none());
        main_menu::draw_language(&memory, 0x300)
    };
    assert_eq!(during_transition(&bytes), Some(*b"esl\0"));
    bytes[0x707] = 4;
    assert_eq!(during_transition(&bytes), None);
    bytes[0x707] = 0;
    assert_eq!(read(&layout, &bytes), Some(0x300));
    layout.rows[0].bounds = Bounds::between([0.8; 2], [0.9; 2]);
    assert_eq!(read(&layout, &bytes), Some(0x300));
    layout.directory += 1;
    assert_eq!(read(&layout, &bytes), None);
    layout.directory -= 1;
    bytes[0x680] = b'x';
    assert_eq!(during_transition(&bytes), None);
    assert_eq!(read(&layout, &bytes), None);
}

#[test]
fn refresh_tracks_additions_removals_and_undo_by_identity() {
    use song_library::quickplay::{Availability, Report};
    let snapshot = Report::from([
        ((10, "first".into()), Availability::Published),
        ((11, "second".into()), Availability::ChartUnavailable),
    ]);
    let before = [(11, "second"), (10, "first")];
    assert!(!needs_refresh(before.into_iter(), &snapshot));
    assert!(needs_refresh(
        before.into_iter().chain([(12, "extra")]),
        &snapshot
    ));
    assert!(needs_refresh([(10, "first")].into_iter(), &snapshot));
    assert!(needs_refresh(
        [(10, "other"), (11, "second")].into_iter(),
        &snapshot
    ));
    assert!(!needs_refresh(std::iter::empty(), &Report::new()));
}

#[test]
fn pending_catalog_offers_a_safe_exit_even_after_removing_the_last_song() {
    struct Unavailable;
    impl Guest for Unavailable {
        fn word(&self, _: u32) -> Option<u32> {
            None
        }
        fn call(&self, _: u32, _: [u64; 4]) -> Option<u32> {
            unreachable!()
        }
        fn initialize(&self, _: u32, _: &[u8]) -> bool {
            unreachable!()
        }
    }
    let mut manager = Manager {
        refresh_required: true,
        ..Default::default()
    };
    let labels = crate::ui_locale::Labels::new(crate::ui_locale::LocaleSource {
        language: *b"esl\0",
        ..Default::default()
    });
    let catalog = manager.catalog();
    assert!(catalog.svg(&labels).contains(labels.pc_song_apply.as_ref()));
    manager.dialog = Some(catalog);
    assert!(manager.activate(Choice::Restart).is_none());
    assert_eq!(manager.activate(Choice::Back), Some(Cue::Back));
    assert!(manager.refresh.is_some());
    assert!(manager.dialog.as_ref().unwrap().targets().is_empty());
    assert_eq!(manager.activate(Choice::Back), None);
    manager.poll(&Unavailable);
    let prompt = manager.dialog.as_mut().unwrap();
    assert!(prompt.status == Status::ConfirmRestart);
    assert_eq!(prompt.choice, Choice::Later);
    assert_eq!(prompt.resolve(Choice::Restart.id()), Some(Choice::Restart));
    assert!(prompt.svg(&labels).contains("REINICIAR AHORA"));
    prompt.navigate(false, false);
    assert_eq!(prompt.choice, Choice::Restart);
    assert_eq!(
        manager.input(0, Button::Circle as u16),
        (true, Some(Cue::Back))
    );
    assert!(manager.dialog.is_none());
    manager.dialog = Some(manager.catalog());
    manager.activate(Choice::Back);
    manager.poll(&Unavailable);
    manager.activate(Choice::Later);
    assert!(manager.dialog.is_none());
}

#[test]
fn dialog_routes_pointer_by_id_and_escapes_untrusted_titles() {
    let dialog = review();
    let svg = dialog.svg(&Default::default());
    assert!(svg.contains("A &amp; B &lt;C&gt;"));
    assert!(svg.contains("2:29"));
    assert!(resvg::usvg::Tree::from_str(&svg, &Default::default()).is_ok());
    let layout = Layout {
        rows: dialog.targets(),
        ..Default::default()
    };
    let bounds = layout.rows[1].bounds;
    let id = layout.hit([bounds.center_x(), bounds.center_y()]).unwrap();
    let mut manager = Manager {
        binding: Some(Binding {
            screen: 10,
            directory: 11,
            button: 12,
            language: *b"eng\0",
        }),
        dialog: Some(dialog),
        ..Default::default()
    };
    assert_eq!(
        manager.pointer(&Action::Focus {
            component: id,
            directory: 11
        }),
        (true, Some(Cue::Focus))
    );
    assert_eq!(
        manager.pointer(&Action::Activate {
            component: id,
            player: 1
        }),
        (true, Some(Cue::Back))
    );
    assert!(
        manager
            .dialog
            .is_some_and(|dialog| dialog.status == Status::Catalog)
    );
}

#[test]
fn dialog_consumes_held_buttons_and_never_offers_add_for_duplicates() {
    let mut manager = Manager {
        dialog: Some(review()),
        ..Default::default()
    };
    assert_eq!(
        manager.input(1, Button::Right as u16),
        (true, Some(Cue::Focus))
    );
    assert_eq!(
        manager.input(1, Button::Cross as u16),
        (true, Some(Cue::Back))
    );
    assert_eq!(manager.input(1, Button::Cross as u16), (true, None));
    assert_eq!(manager.input(1, 0), (true, None));
    assert_eq!(
        manager.input(1, Button::Circle as u16),
        (true, Some(Cue::Back))
    );
    assert!(manager.dialog.is_none());
    let duplicate = Dialog::notice(Status::Duplicate);
    assert!(duplicate.resolve(Choice::Add.id()).is_none());
    assert_eq!(duplicate.targets().len(), 1);
}

#[test]
fn unavailable_chart_shows_both_title_ids_without_changing_the_library_actions() {
    let mut dialog = review();
    dialog.status = Status::Unavailable;
    let svg = dialog.svg(&Default::default());
    assert!(svg.contains("BLUS12345") && svg.contains("BLES00532"));
    assert_eq!(dialog.resolve(Choice::Remove.id()), Some(Choice::Remove));
    assert!(dialog.resolve(Choice::Add.id()).is_none());
    dialog.status = Status::Installed;
    assert!(!dialog.svg(&Default::default()).contains("BLUS12345"));
}
