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
    assert_eq!(read(&layout, &bytes), Some(0x300));
    layout.rows[0].bounds = Bounds::between([0.8; 2], [0.9; 2]);
    assert_eq!(read(&layout, &bytes), Some(0x300));
    layout.directory += 1;
    assert_eq!(read(&layout, &bytes), None);
    layout.directory -= 1;
    bytes[0x680] = b'x';
    assert_eq!(read(&layout, &bytes), None);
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
