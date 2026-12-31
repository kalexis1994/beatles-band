use super::*;

const SCREEN: u32 = 0x100;
const PANEL: u32 = 0x200;
const DIRECTORY: u32 = 0x300;
const CAMERA: u32 = 0x600;
const TABLE: u32 = 0x800;
const FIRST: u32 = 0x1000;
const SECOND: u32 = 0x2000;

struct Fixture(Vec<u8>);
impl Fixture {
    fn set(&mut self, address: u32, value: u32) {
        self.0[address as usize..][..4].copy_from_slice(&value.to_be_bytes());
    }
    fn read(&self) -> Option<Layout> {
        self.with_memory(|memory| snapshot(memory, &|_| Some(12)).0)
    }
    fn with_memory<T>(&self, read: impl FnOnce(&Memory<'_>) -> T) -> T {
        let copy = |address, length: &mut [u8]| {
            let start = if address == BAND_UI {
                0
            } else {
                address as usize
            };
            let Some(bytes) = self.0.get(start..start + length.len()) else {
                return false;
            };
            length.copy_from_slice(bytes);
            true
        };
        read(&Memory(&copy))
    }
    fn button(&mut self, id: u32, z: f32, focused: bool) {
        self.set(id, 0xac7300);
        self.set(id + 4, 0x01000000);
        self.set(id + 0x1f8, 0xac745c);
        self.set(id + 0x214, DIRECTORY);
        self.set(id + 0x100, focused.into());
        self.set(id + 0xa0, 1f32.to_bits());
        self.set(id + 0xc8, 1f32.to_bits());
        self.set(id + 0xd8, z.to_bits());
        let text = id + 0x300;
        let line = id + 0x500;
        self.set(id + 0x148, text);
        self.set(text, 0xb00608);
        self.set(text + 0xfc, line);
        self.set(text + 0x100, line + 80);
        self.set(line, 0.08f32.to_bits());
        self.set(line + 0x44, (-0.25f32).to_bits());
        self.set(line + 0x48, 0.5f32.to_bits());
    }
    fn menu() -> Self {
        let mut guest = Self(vec![0; 0x3000]);
        guest.set(0, BAND_UI_VTABLE);
        guest.set(0x20, SCREEN);
        guest.set(0x34, CAMERA);
        guest.set(SCREEN + 0x30, PANEL);
        guest.set(PANEL + 4, DIRECTORY);
        guest.set(PANEL + 0x24, 1);
        guest.set(DIRECTORY, PANEL_DIRECTORY);
        guest.set(DIRECTORY + 4, TABLE);
        guest.set(DIRECTORY + 8, 2);
        guest.set(DIRECTORY + 0x1f4, SECOND);
        guest.set(CAMERA, 0xb041e8);
        guest.set(CAMERA + 0x180, 1f32.to_bits());
        guest.set(CAMERA + 0x1a4, (-1f32).to_bits());
        guest.set(CAMERA + 0x1b8, 1f32.to_bits());
        guest.set(TABLE, 1);
        guest.set(TABLE + 4, SECOND + 0x1f8);
        guest.set(TABLE + 8, 2);
        guest.set(TABLE + 12, FIRST + 0x1f8);
        guest.button(FIRST, 0.2, false);
        guest.button(SECOND, -0.2, true);
        guest.set(FIRST + 0x11c, SECOND);
        guest
    }
}

mod difficulty;
mod profile_dialog_tests;

#[test]
fn setup_requires_the_title_object_and_its_active_locale() {
    let mut guest = Fixture::menu();
    guest.set(SCREEN, 0xac3998);
    guest.set(SCREEN + 0x18, 0x2900);
    guest.0[0x2900..0x290e].copy_from_slice(b"splash_screen\0");
    guest.0[0x2a00..0x2a04].copy_from_slice(b"esl\0");
    let observe = |guest: &Fixture| {
        let copy = |address, out: &mut [u8]| {
            if address == locale::LANGUAGE {
                out.copy_from_slice(&0x2a00u32.to_be_bytes());
                return true;
            }
            let start = if address == BAND_UI {
                0
            } else {
                address as usize
            };
            let Some(bytes) = guest.0.get(start..start + out.len()) else {
                return false;
            };
            out.copy_from_slice(bytes);
            true
        };
        snapshot(&Memory(&copy), &|_| None).1
    };
    assert!(observe(&guest) == Observation::Title(*b"esl\0"));
    guest.set(SCREEN, 0xdeadbeef);
    assert!(observe(&guest) == Observation::Outside);
    guest.set(SCREEN, 0xac3998);
    guest.0[0x2900..0x2913].copy_from_slice(b"intro_movie_screen\0");
    assert!(observe(&guest) == Observation::Intro);
    guest.set(4, 1);
    assert!(observe(&guest) == Observation::Transition);
}

#[test]
fn native_order_focus_and_projection_are_independent_of_the_renderer() {
    let mut guest = Fixture::menu();
    let menu = guest.read().unwrap();
    assert_eq!(menu.selected, SECOND);
    assert_eq!(menu.hit([960. / 1920., 438. / 1080.]), Some(FIRST));
    assert_eq!(menu.hit([0.5, 0.595]), Some(SECOND));
    assert_eq!(menu.hit([0.5, 0.5]), None);
    guest.set(FIRST + 0x100, 2);
    let menu = guest.read().unwrap();
    assert_eq!(menu.selected, SECOND);
    assert_eq!(menu.hit([0.5, 0.405]), None);
}

#[test]
fn invalid_or_changing_guest_objects_never_produce_stale_hits() {
    for (address, value) in [
        (0, 0),
        (4, 1),
        (0x20, u32::MAX),
        (DIRECTORY + 8, 1025),
        (DIRECTORY + 0x1f4, FIRST),
        (SECOND + 4, 0),
        (SECOND + 0x214, DIRECTORY + 4),
        (SECOND + 0x100, 2),
        (SECOND + 0x148, 0xffff_ff00),
        (SECOND + 0xd8, f32::NAN.to_bits()),
        (CAMERA + 0x1b8, 0),
        (SECOND + 0x400, 0),
    ] {
        let mut guest = Fixture::menu();
        guest.set(address, value);
        assert!(guest.read().is_none(), "address {address:x}");
    }
}

#[test]
fn hidden_or_foreign_help_bar_does_not_receive_clicks() {
    use input_prompts::controls::Button;
    let mut guest = Fixture::menu();
    guest.0.resize(0x7000, 0);
    let panel = 0x3000;
    let directory = 0x3200;
    let table = 0x3300;
    let group = 0x3500;
    let caption = 0x4000;
    let icon = 0x5000;
    let fret = 0x6000;
    guest.set(0x78, panel);
    guest.set(panel, 0xab817c);
    guest.set(panel + 4, directory);
    guest.set(panel + 0x88, SCREEN);
    guest.set(directory, PANEL_DIRECTORY);
    guest.set(directory + 4, table);
    guest.set(directory + 8, 4);
    guest.set(group, 0xafc868);
    guest.set(group + 20, 0x01000000);
    for (i, (name, object)) in [
        ("cancel.grp", group + 0x170),
        ("cancel_text.lbl", caption + 0x238),
        ("cancel_icon_vocal.lbl", icon + 0x238),
        ("cancel_icon_fret.lbl", fret + 0x238),
    ]
    .into_iter()
    .enumerate()
    {
        let offset = 0x3400 + i * 32;
        guest.0[offset..offset + name.len()].copy_from_slice(name.as_bytes());
        guest.set(table + i as u32 * 8, offset as u32);
        guest.set(table + i as u32 * 8 + 4, object);
    }
    for (address, x) in [(caption, -0.35f32), (icon, -0.7f32), (fret, 0.2f32)] {
        guest.button(address, -0.85, false);
        guest.set(address, 0xabae48);
        guest.set(address + 0xd0, x.to_bits());
    }
    guest.set(fret + 4, 0);
    let menu = guest.read().unwrap();
    let expanded = guest.with_memory(|memory| {
        help_bar::read(
            memory,
            panel,
            SCREEN,
            ScreenKind::Menu,
            CAMERA,
            Some([0.5; 2]),
        )
        .unwrap()
    });
    let back = menu
        .prompts
        .iter()
        .find(|target| target.action == Some(Button::Circle))
        .unwrap();
    assert_eq!(expanded[0].id, back.id);
    assert!(expanded[0].action == back.action);
    let distance = |bounds: super::super::layout::Bounds| bounds.center_y() - 0.5;
    assert!((distance(expanded[0].bounds) - distance(back.bounds) / 0.95).abs() < 1e-5);
    assert_eq!(menu.hit([0.6, 0.90]), None);
    for x in [0.17, 0.34] {
        let hit = menu.hit([x, 0.90]).unwrap();
        assert!(matches!(menu.prompt(hit), Some(Button::Circle)));
    }
    guest.set(fret + 4, 0x01000000);
    guest.set(icon + 4, 0);
    let guitar = guest.read().unwrap();
    let hit = guitar.hit([0.6, 0.90]).unwrap();
    assert!(matches!(guitar.prompt(hit), Some(Button::Circle)));
    assert_eq!(guitar.hit([0.17, 0.90]), None);
    guest.set(DIRECTORY + 0x1f4, 0);
    let without_focus = guest.read().unwrap();
    assert!(without_focus.rows.is_empty());
    assert!(without_focus.activation_component().is_none());
    let back = without_focus.hit([0.34, 0.90]).unwrap();
    assert!(matches!(without_focus.prompt(back), Some(Button::Circle)));
    guest.set(DIRECTORY + 0x1f4, SECOND);
    guest.set(panel + 0x88, SCREEN + 4);
    assert_eq!(guest.read().unwrap().hit([0.34, 0.90]), None);
    // Only the pause overlay inherits gameplay prompts.
    guest.set(panel + 0x88, 0x2a00);
    guest.set(0x2a18, 0x2b00);
    guest.0[0x2b00..0x2b0c].copy_from_slice(b"game_screen\0");
    assert!(guest.read().unwrap().prompts.is_empty());
    guest.set(SCREEN + 0x18, 0x2900);
    guest.0[0x2900..0x290d].copy_from_slice(b"pause_screen\0");
    assert!(guest.read().unwrap().hit([0.34, 0.90]).is_some());
    guest.0[0x2b0b] = b'_';
    assert!(guest.read().unwrap().prompts.is_empty());
    guest.set(panel + 0x88, SCREEN);
    guest.set(group + 20, 0);
    assert!(guest.read().unwrap().prompts.is_empty());
}

#[test]
fn button_grid_uses_both_axes_without_navigation_links() {
    let mut guest = Fixture::menu();
    guest.0.resize(0x5000, 0);
    guest.set(DIRECTORY + 8, 4);
    guest.set(FIRST + 0x11c, 0);
    for (index, id) in [SECOND, FIRST, 0x4000, 0x3000].into_iter().enumerate() {
        guest.set(TABLE + index as u32 * 8, index as u32 + 1);
        guest.set(TABLE + index as u32 * 8 + 4, id + 0x1f8);
        guest.button(id, if index % 2 == 0 { -0.2 } else { 0.2 }, id == SECOND);
        let x: f32 = if index < 2 { -0.4 } else { 0.4 };
        guest.set(id + 0xd0, x.to_bits());
    }
    let layout = guest.read().unwrap();
    assert_eq!(layout.hit([0.31, 0.405]), Some(FIRST));
    assert_eq!(layout.hit([0.69, 0.405]), Some(0x3000));
    assert_eq!(layout.hit([0.31, 0.595]), Some(SECOND));
    assert_eq!(layout.hit([0.69, 0.595]), Some(0x4000));
    assert_eq!(layout.hit([0.5, 0.405]), None);
    guest.set(0x3004, 0);
    guest.set(0x4100, 2);
    let layout = guest.read().unwrap();
    assert_eq!(layout.hit([0.69, 0.405]), None);
    assert_eq!(layout.hit([0.69, 0.595]), None);
}

#[path = "list_tests.rs"]
mod list_tests;

#[test]
fn completed_back_navigation_restores_hits_only_after_transition() {
    let mut guest = Fixture::menu();
    guest.set(8, 0x0100_0000);
    guest.set(4, 1);
    assert!(guest.read().is_none());
    guest.set(4, 0);
    assert_eq!(guest.read().unwrap().hit([0.5, 0.405]), Some(FIRST));
    guest.set(8, 0x0200_0000);
    assert!(guest.read().is_none());
}
#[test]
fn detail_panel_preserves_back_without_an_activatable_row() {
    use crate::menu::{Action, Bounds, Menu, interaction_tests::click, layout};
    use input_prompts::controls::Button;
    let mut prompts = vec![layout::Target {
        id: 800,
        action: Some(Button::Cross),
        bounds: Bounds::between([0.8, 0.9], [0.95, 0.95]),
        scale: [1., 1.],
        anchor: [0., 0., 0.],
    }];
    prompts.push(layout::Target {
        id: 801,
        action: Some(Button::Circle),
        bounds: Bounds::between([0.05, 0.9], [0.20, 0.95]),
        scale: [1., 1.],
        anchor: [0., 0., 0.],
    });
    let detail = help_bar::back_only(1, 123, prompts).unwrap();
    assert_eq!(detail.hit([0.9, 0.92]), None);
    let mut menu = Menu::default();
    menu.publish(detail);
    click(&mut menu, [0.12, 0.92]);
    assert_eq!(menu.read(), Action::Back);
    assert_eq!(menu.read(), Action::None);
}

#[test]
fn audio_track_uses_projected_keys_and_requires_a_live_button_and_slider() {
    const SLIDER: u32 = 0x3000;
    const ANIMATION: u32 = 0x3600;
    let mut guest = Fixture::menu();
    guest.0.resize(0x4000, 0);
    guest.set(DIRECTORY + 8, 3);
    guest.set(TABLE + 16, 0x3200);
    guest.set(TABLE + 20, SLIDER + 0x15c);
    guest.0[0x3200..0x3208].copy_from_slice(b"sfx.sld\0");
    guest.0[0x3220..0x3228].copy_from_slice(b"sfx.btn\0");
    guest.set(FIRST + 0x210, 0x3220);
    guest.set(SLIDER, 0xaf60b8);
    guest.set(SLIDER + 4, 1 << 24);
    guest.set(SLIDER + 0xa0, 0.001f32.to_bits());
    guest.set(SLIDER + 0xd0, 0.5f32.to_bits());
    guest.set(SLIDER + 0xd8, 0.2f32.to_bits());
    guest.set(SLIDER + 0x130, 0x3300);
    guest.set(SLIDER + 0x14c, u32::MAX);
    guest.set(SLIDER + 0x150, 5);
    guest.set(SLIDER + 0x154, 12);
    guest.set(SLIDER + 0x15c, 0xaf623c);
    guest.set(SLIDER + 0x178, DIRECTORY);
    guest.set(0x331c, 0x3400);
    guest.set(0x3400, 0xafb438);
    guest.set(0x3404, 0x3500);
    guest.set(0x3408, 1);
    guest.set(0x3500, 0x3520);
    guest.set(0x3504, ANIMATION + 0x54);
    guest.0[0x3520..0x3528].copy_from_slice(b"pod.tnm\0");
    guest.set(ANIMATION, 0xb00c84);
    guest.set(ANIMATION + 0x2c, 0x3700);
    guest.set(ANIMATION + 0x30, 0x3740);
    guest.set(0x3700, (-95f32).to_bits());
    guest.set(0x3720, 100f32.to_bits());

    let menu = guest.read().unwrap();
    let track = menu.slider_at([0.74, 0.405]).unwrap();
    assert_eq!((track.row, track.current, track.last), (FIRST, 5, 11));
    assert!((track.start - 0.692375).abs() < 0.0001);
    assert!((track.end - 0.785).abs() < 0.0001);
    for (address, value) in [
        (FIRST + 0x100, 2),
        (SLIDER + 4, 0),
        (SLIDER + 0x178, DIRECTORY + 4),
        (SLIDER + 0x150, 12),
        (SLIDER + 0x154, 1),
        (SLIDER + 0x158, 1 << 24),
        (ANIMATION + 0x30, 0x3704),
        (0x3720, f32::NAN.to_bits()),
        (0x3220, 0),
    ] {
        let mut invalid = Fixture(guest.0.clone());
        invalid.set(address, value);
        assert!(
            invalid.read().unwrap().sliders.is_empty(),
            "address {address:x}"
        );
    }
    guest.set(SECOND + 0x100, 0);
    guest.set(DIRECTORY + 0x1f4, SLIDER);
    guest.set(SLIDER + 0x100, 1);
    assert!(guest.read().is_none());
    guest.set(SLIDER + 0x14c, 5);
    assert_eq!(guest.read().unwrap().editing().unwrap().row, FIRST);
}

#[test]
fn gameplay_uses_the_exact_active_screen_even_without_a_menu_directory() {
    let mut guest = Fixture::menu();
    guest.set(SCREEN + 0x18, 0x2900);
    guest.0[0x2900..0x290c].copy_from_slice(b"game_screen\0");
    guest.set(PANEL + 4, 0);
    let song = guest.read().unwrap();
    assert!(song.playing());
    assert!(song.rows.is_empty());
    guest.set(4, 1);
    assert!(guest.read().is_none());
    guest.set(4, 0);
    guest.0[0x290b] = b'_';
    assert!(guest.read().is_none());
    guest.set(PANEL + 4, DIRECTORY);
    guest.0[0x2900..0x290d].copy_from_slice(b"pause_screen\0");
    assert_eq!(guest.read().unwrap().kind, ScreenKind::Pause);
}
