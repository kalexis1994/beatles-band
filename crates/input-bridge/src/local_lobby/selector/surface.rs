use super::{HEIGHT, StylePrompts, View, WIDTH, artwork};
use crate::render::ui_fonts as fonts;
use crate::ui_locale::{Labels, LocaleSource};
use resvg::{tiny_skia, usvg};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

// Menu SVGs keep their existing layout. A projected highway can run all
// the way to the bottom of the 1080-line canvas, past the menu safe area.
const SURFACE_HEIGHT: u32 = 1080 - super::TOP;

#[derive(Clone, PartialEq, Eq)]
enum Panel {
    Updates(crate::menu::updates::View),
    SongThumb(crate::menu::SongThumb),
    Song(crate::menu::SongDialog),
    Name(crate::first_run::Field),
    Roles(View),
    Settings(crate::settings_art::SettingsArt),
    Display(crate::display_art::Artwork),
    Styles(StylePrompts),
}

pub(crate) fn fade(elapsed: Duration) -> f32 {
    let t = (elapsed.as_secs_f32() / 0.36).min(1.0);
    t * t * (3.0 - 2.0 * t)
}

#[derive(Default)]
struct Cache {
    highway: Option<tiny_skia::Pixmap>,
    // Both the RSX flip and the frame clock can present the same texture.
    // Track the successful blend's write serial, never a frame number or
    // panel hash. The same artwork must be blended again on a fresh scene.
    composited: BTreeMap<u32, (usize, u64)>,
    opened: Option<Instant>,
    options: Option<usvg::Options<'static>>,
    frame: Option<(Panel, LocaleSource, tiny_skia::Pixmap)>,
}

impl Cache {
    fn pixels(&mut self, view: Panel, labels: &Labels) -> Option<&[u8]> {
        if self
            .frame
            .as_ref()
            .is_none_or(|(last, source, _)| *last != view || *source != labels.source)
        {
            let options = self.options.get_or_insert_with(fonts);
            let svg = match view.clone() {
                Panel::Updates(page) => page.svg(labels),
                Panel::SongThumb(thumb) => thumb.svg(WIDTH, HEIGHT, super::LEFT, super::TOP),
                Panel::Song(dialog) => dialog.svg(labels),
                Panel::Name(field) => field.svg(WIDTH, HEIGHT, super::LEFT, super::TOP),
                Panel::Roles(roles) => artwork::svg(roles, labels),
                Panel::Styles(styles) => styles.svg(),
                Panel::Settings(grid) => grid.svg(WIDTH, HEIGHT, super::LEFT, super::TOP),
                Panel::Display(art) => art.svg(WIDTH, HEIGHT, super::LEFT, super::TOP),
            };
            let tree = usvg::Tree::from_str(&svg, options)
                .inspect_err(|error| eprintln!("[selector] Cannot render artwork: {error}"))
                .ok()?;
            let mut image = tiny_skia::Pixmap::new(WIDTH, SURFACE_HEIGHT)?;
            resvg::render(&tree, tiny_skia::Transform::identity(), &mut image.as_mut());
            if let Panel::Song(dialog) = &view {
                dialog.draw_assets(&mut image);
            }
            self.frame = Some((view, labels.source, image));
            if super::super::trace_enabled() {
                eprintln!("[selector] updated panel");
            }
        }
        Some(self.frame.as_ref()?.2.data())
    }
}

thread_local! { static CACHE: RefCell<Cache> = RefCell::default(); }

/// Live Draw serializes both paths on its flip thread. Texture addresses
/// are opaque identity tokens. A renderer slot can acquire a new texture.
#[unsafe(no_mangle)]
pub extern "C" fn band_panel_composited(slot: u32, texture: usize, serial: u64) -> u32 {
    CACHE.with_borrow(|cache| u32::from(cache.composited.get(&slot) == Some(&(texture, serial))))
}

/// Called only after the renderer has recorded a successful panel write.
#[unsafe(no_mangle)]
pub extern "C" fn band_panel_record_write(slot: u32, texture: usize, serial: u64) {
    CACHE.with_borrow_mut(|cache| {
        cache.composited.insert(slot, (texture, serial));
    });
}

#[repr(C)]
pub struct PanelBounds {
    left: u32,
    top: u32,
    width: u32,
    height: u32,
}

#[unsafe(no_mangle)]
pub extern "C" fn band_selector_bounds() -> PanelBounds {
    PanelBounds {
        left: super::LEFT,
        top: super::TOP,
        width: WIDTH,
        height: SURFACE_HEIGHT,
    }
}

/// # Safety
/// Live Draw owns a mapped, exclusively reserved upload span of at least
/// capacity bytes until this synchronous callback returns.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn band_selector_rgba(
    destination: *mut u8,
    capacity: u32,
    width: u32,
    height: u32,
) -> f32 {
    if destination.is_null()
        || width != WIDTH
        || height != SURFACE_HEIGHT
        || capacity < WIDTH * SURFACE_HEIGHT * 4
    {
        return 0.0;
    }
    let (view, labels, tracks, heads) = {
        let input = crate::state();
        let styles = input.lobby.style_prompts;
        let view = input.lobby.view().map(Panel::Roles).or_else(|| {
            (styles != StylePrompts::default() && !input.lobby.transitioning)
                .then_some(Panel::Styles(styles))
        });
        let view = input
            .updates
            .view()
            .map(Panel::Updates)
            .or_else(|| input.song_dialog.clone().map(Panel::Song))
            .or_else(|| input.setup.field().map(Panel::Name))
            .or(view)
            .or_else(|| input.display_art.map(Panel::Display))
            .or_else(|| input.settings_art.map(Panel::Settings))
            .or_else(|| input.menu.song_thumb_highlight().map(Panel::SongThumb));
        (
            view,
            input.labels.clone(),
            input.live_tracks.tracks.clone(),
            input.drums.heads.clone(),
        )
    };
    CACHE.with_borrow_mut(|cache| {
        let Some(view) = view else {
            cache.opened = None;
            if tracks.is_empty() && heads.is_empty() {
                return 0.0;
            }
            if cache.highway.is_none() {
                cache.highway = tiny_skia::Pixmap::new(WIDTH, SURFACE_HEIGHT);
            }
            let Some(canvas) = cache.highway.as_mut() else {
                return 0.0;
            };
            canvas.data_mut().fill(0);
            crate::menu::live_track::draw(canvas, &tracks, [super::LEFT as f32, super::TOP as f32]);
            crate::menu::pro_drums::draw(canvas, &heads, [super::LEFT as f32, super::TOP as f32]);
            // SAFETY: the canvas and the validated exclusive upload span have identical dimensions.
            let upload =
                unsafe { std::slice::from_raw_parts_mut(destination, canvas.data().len()) };
            upload.copy_from_slice(canvas.data());
            return 1.0;
        };
        let Some(bytes) = cache.pixels(view.clone(), &labels) else {
            return 0.0;
        };
        // SAFETY: the validated dimensions match the exclusive upload span.
        let upload = unsafe { std::slice::from_raw_parts_mut(destination, bytes.len()) };
        upload.copy_from_slice(bytes);
        match view {
            Panel::Song(_) | Panel::Roles(_) => {
                fade(cache.opened.get_or_insert_with(Instant::now).elapsed())
            }
            Panel::Updates(_)
            | Panel::SongThumb(_)
            | Panel::Name(_)
            | Panel::Styles(_)
            | Panel::Settings(_)
            | Panel::Display(_) => {
                cache.opened = None;
                1.
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "linux")]
    #[test]
    fn explicit_desktop_font_names_have_a_linux_fallback() {
        let options = fonts();
        let db = &options.fontdb;
        assert_eq!(db.family_name(&usvg::fontdb::Family::Serif), "DejaVu Sans");
        assert_eq!(
            db.family_name(&usvg::fontdb::Family::SansSerif),
            "DejaVu Sans"
        );
    }

    #[test]
    fn repeated_presents_only_blend_once_per_surface_write() {
        for _ in 0..2 {
            // A skipped or failed blend leaves the same scene eligible.
            assert_eq!(band_panel_composited(0, 101, 20), 0);
        }
        band_panel_record_write(0, 101, 21);
        band_panel_record_write(1, 102, 22);
        assert_eq!(band_panel_composited(0, 101, 21), 1);
        assert_eq!(band_panel_composited(1, 102, 22), 1);
        assert_eq!(band_panel_composited(0, 103, 21), 0);
        assert_eq!(band_panel_composited(0, 101, 23), 0);
        band_panel_record_write(0, 101, 24);
        assert_eq!(band_panel_composited(0, 101, 24), 1);
    }

    #[test]
    fn opening_fade_finishes_and_stays_opaque() {
        assert_eq!(fade(Duration::ZERO), 0.);
        assert_eq!(fade(Duration::from_millis(180)), 0.5);
        assert_eq!(fade(Duration::from_millis(360)), 1.);
        assert_eq!(fade(Duration::from_secs(2)), 1.);
    }

    #[test]
    fn highway_upload_reaches_the_bottom_without_moving_the_menu() {
        let bounds = band_selector_bounds();
        assert_eq!(bounds.top, super::super::TOP);
        assert_eq!(bounds.top + bounds.height, 1080);
        assert!(bounds.height >= HEIGHT);
    }

    #[test]
    fn rejects_missing_short_or_mismatched_uploads_before_writing() {
        let mut pixel = [42; 4];
        // SAFETY: The null span has length zero. Both other calls borrow
        // the full four-byte array exclusively until they return.
        unsafe {
            assert_eq!(
                band_selector_rgba(std::ptr::null_mut(), 0, WIDTH, SURFACE_HEIGHT),
                0.0
            );
            assert_eq!(
                band_selector_rgba(pixel.as_mut_ptr(), 4, WIDTH, SURFACE_HEIGHT),
                0.0
            );
            assert_eq!(band_selector_rgba(pixel.as_mut_ptr(), 4, 1, 1), 0.0);
        }
        assert_eq!(pixel, [42; 4]);
    }

    #[test]
    fn device_icons_render_distinct_shapes_inside_the_marker_at_game_size() {
        use input_prompts::device_icons::DeviceIcon;
        let mut rendered = Vec::new();
        for icon in DeviceIcon::ALL {
            let svg = format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="36" height="24"><g transform="scale(.375)">{}</g></svg>"#,
                icon.svg()
            );
            let tree = usvg::Tree::from_str(&svg, &usvg::Options::default()).unwrap();
            let mut pixels = tiny_skia::Pixmap::new(36, 24).unwrap();
            resvg::render(
                &tree,
                tiny_skia::Transform::identity(),
                &mut pixels.as_mut(),
            );
            assert!(
                pixels.pixels().iter().filter(|p| p.red() > 185).count() > 90,
                "{icon:?}"
            );
            assert!(!rendered.contains(&pixels));
            rendered.push(pixels);
        }
    }

    #[test]
    fn panel_has_the_upload_extent_and_only_redraws_on_change() {
        let mut cache = Cache {
            options: Some(usvg::Options::default()),
            ..Default::default()
        };
        let mut view = View {
            footer_center: super::super::footer::center(None),
            vocals: Default::default(),
            tokens: [None; super::super::PORT_COUNT],
            hints: Default::default(),
            profiles: [
                Some(input_prompts::controls::Device::Keyboard),
                Some(input_prompts::controls::Device::Xbox),
                None,
                None,
            ],
            anchors: [[300, 200]; 4],
            hover: None,
            leader: None,
            can_start: false,
        };
        let pixels = cache
            .pixels(Panel::Roles(view), &Labels::default())
            .unwrap();
        let bounds = band_selector_bounds();
        assert_eq!(pixels.len(), (bounds.width * bounds.height * 4) as usize);
        assert!(
            pixels[(WIDTH * HEIGHT * 4) as usize..]
                .iter()
                .all(|&b| b == 0)
        );
        let address = pixels.as_ptr();
        let original = pixels.to_vec();
        assert_eq!(
            cache
                .pixels(Panel::Roles(view), &Labels::default())
                .unwrap()
                .as_ptr(),
            address
        );
        view.tokens[0] = Some(super::super::Token {
            icon: input_prompts::device_icons::DeviceIcon::Keyboard,
            role: super::super::ROLES[0],
            status: super::super::Status::Selecting,
        });
        assert!(
            cache
                .pixels(Panel::Roles(view), &Labels::default())
                .unwrap()
                != original
        );
    }
}
