use super::*;

const LIST: u32 = 0x3000;
const PROVIDER: u32 = 0x3400;
const WIDGET: u32 = 0x3500;
const WIDGETS: u32 = 0x3600;
const CELLS: u32 = 0x3700;
const FIRST_SLOT: u32 = 0x3800;

fn list_fixture() -> Fixture {
    let mut guest = Fixture::menu();
    guest.0.resize(0x7000, 0);
    guest.set(DIRECTORY + 0x1f4, LIST);
    guest.set(LIST, list_slots::BAND_LIST);
    guest.set(LIST + 4, 0x01000000);
    guest.set(LIST + 0x100, 1);
    guest.set(LIST + 0x2c8, DIRECTORY);
    guest.set(LIST + 0x198, 2);
    guest.set(LIST + 0x1b0, PROVIDER);
    guest.set(PROVIDER, 0xac4204);
    guest.set(LIST + 0x1c0, 6);
    guest.set(LIST + 0x1c4, 6);
    guest.set(LIST + 0x188, WIDGETS);
    guest.set(LIST + 0x18c, WIDGETS + 4);
    guest.set(LIST + 0x190, WIDGETS + 4);
    guest.set(WIDGETS, WIDGET);
    guest.set(WIDGET, 0xaf4ae0);
    guest.set(WIDGET + 0x4c, LIST);
    guest.set(WIDGET + 0x50, CELLS);
    guest.set(WIDGET + 0x54, CELLS + 12);
    guest.set(WIDGET + 0x58, CELLS + 12);
    // Two visible rows and one extra label used during scrolling.
    for i in 0..3 {
        let slot = FIRST_SLOT + i * 16;
        let label = 0x4000 + i * 0x1000;
        guest.set(CELLS + i * 4, slot);
        guest.set(slot, 0xaf4ba0);
        guest.set(slot + 4, WIDGET);
        guest.set(slot + 8, label);
        guest.button(label, 0.2 - 0.4 * i as f32, false);
        guest.set(label, 0xabae48);
        guest.set(label + 0x158, 4);
    }
    guest
}

#[test]
fn recycled_labels_resolve_to_the_current_logical_row_only() {
    let mut guest = list_fixture();
    let layout = guest.read().unwrap();
    assert_eq!(layout.selected, 6);
    assert_eq!(layout.hit([0.5, 0.405]), Some(6));
    assert_eq!(layout.hit([0.5, 0.595]), Some(7));
    assert_eq!(layout.hit([0.5, 0.785]), None);
    guest.set(LIST + 0x1c4, 11);
    let moving = guest.read().unwrap();
    assert!(moving.scrolling());
    assert!(moving.rows.is_empty());
    assert_eq!(moving.selected, 11);
    assert_eq!(moving.hit([0.5, 0.405]), None);
    guest.set(LIST + 0x1c0, 11);
    let last = guest.read().unwrap();
    assert_eq!(last.hit([0.5, 0.405]), Some(11));
    assert_eq!(last.hit([0.5, 0.595]), None);
    assert!(!layout.same_rows(&last));
}

#[test]
fn malformed_or_unsupported_windows_never_offer_targets() {
    for (field, value) in [
        (PROVIDER, 0),
        (LIST + 0x198, u32::MAX),
        (LIST + 0x194, 0x01000000),
        (LIST + 0x1a4, 0x01000000),
        (LIST + 0x1c8, 2),
        (LIST + 0x2c8, 0),
        (WIDGET + 0x4c, 0),
        (WIDGET + 0x58, CELLS),
        (LIST + 0x188, u32::MAX),
    ] {
        let mut guest = list_fixture();
        guest.set(field, value);
        assert!(guest.read().is_none(), "field {field:x}");
    }
}

#[test]
fn missing_label_never_renumbers_the_next_row() {
    let mut guest = list_fixture();
    guest.set(FIRST_SLOT + 4, 0);
    let layout = guest.read().unwrap();
    assert_eq!(layout.hit([0.5, 0.405]), None);
    assert_eq!(layout.hit([0.5, 0.595]), Some(7));
}

#[test]
fn wrapped_description_belongs_to_the_same_list_item() {
    let mut guest = list_fixture();
    let second_line = 0x4500 + 80;
    guest.set(0x4300 + 0x100, second_line + 80);
    guest.set(second_line, 0.08f32.to_bits());
    guest.set(second_line + 0x40, (-0.10f32).to_bits());
    guest.set(second_line + 0x44, (-0.25f32).to_bits());
    guest.set(second_line + 0x48, 0.5f32.to_bits());
    let layout = guest.read().unwrap();
    assert_eq!(layout.hit([0.5, 0.4525]), Some(6));
    assert_eq!(layout.hit([0.5, 0.50]), None);
    assert_eq!(layout.hit([0.5, 0.595]), Some(7));
}

#[test]
fn native_song_thumb_moves_with_its_mesh_and_requires_the_owner() {
    let mut guest = list_fixture();
    let mesh = 0x6400;
    let name = 0x6800;
    guest.set(SCREEN + 0x18, 0x6900);
    guest.0[0x6900..0x6913].copy_from_slice(b"song_select_screen\0");
    guest.set(LIST + 0x2ac, 0xacb190);
    guest.set(LIST + 0x2b8, LIST + 0x2ac);
    guest.set(LIST + 0x2c4, 0x6940);
    guest.0[0x6940..0x6949].copy_from_slice(b"song.lst\0");
    guest.set(LIST + 0x1a8, 1);
    guest.0[0x6800..0x680c].copy_from_slice(b"scroll.mesh\0");
    guest.set(TABLE, name);
    guest.set(TABLE + 4, mesh);
    for (offset, value) in [
        (0, 0xb04754),
        (12, mesh),
        (0x18, name),
        (0x1c, DIRECTORY),
        (0x28, 0xb04648),
        (0x2c, 0x01000000),
        (0x3c, (-1f32).to_bits()),
        (0xe0, 0.07f32.to_bits()),
        (0xf8, 0.6f32.to_bits()),
        (0x100, 0f32.to_bits()),
    ] {
        guest.set(mesh + offset, value);
    }
    let mut input = crate::Input::default();
    for x in [0.6f32, 0.4] {
        guest.set(mesh + 0xf8, x.to_bits());
        let layout = guest.read().unwrap();
        assert!(layout.song_bar.is_some());
        input.menu.publish(layout);
        assert!(input.bar_event([0.5 + 0.475 * x, 0.53], &crate::menu::PointerEvent::Press));
        assert!(input.bar_event([0.1, 0.99], &crate::menu::PointerEvent::Release));
        assert_eq!(
            input.menu.read(),
            crate::menu::Action::SetListWindow {
                component: LIST,
                selected: 10,
                first: 10,
            }
        );
    }
    guest.set(mesh + 0x1c, 0);
    assert!(guest.read().unwrap().song_bar.is_none());
}
