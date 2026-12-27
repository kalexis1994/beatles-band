use super::{HEIGHT, StylePrompts, View, WIDTH, artwork};
use crate::ui_locale::{Labels, LocaleSource};
use resvg::{tiny_skia, usvg};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Panel {
    Name(crate::first_run::Field),
    Roles(View),
    Settings(crate::settings_art::SettingsArt),
    Styles(StylePrompts),
}

pub(crate) fn fade(elapsed: Duration) -> f32 {
    let t = (elapsed.as_secs_f32() / 0.36).min(1.0);
    t * t * (3.0 - 2.0 * t)
}

#[derive(Default)]
struct Cache {
    // Both the RSX flip and the frame clock can present the same texture.
    // Track the successful blend's write serial, never a frame number or
    // panel hash. The same artwork must be blended again on a fresh scene.
    composited: BTreeMap<u32, (usize, u64)>,
    opened: Option<Instant>,
    options: Option<usvg::Options<'static>>,
    frame: Option<(Panel, LocaleSource, tiny_skia::Pixmap)>,
}

fn fonts() -> usvg::Options<'static> {
    let mut options = usvg::Options::default();
    if let Some(root) = std::env::var_os("WINDIR") {
        let directory = std::path::PathBuf::from(root).join("Fonts");
        for font in ["ariblk.ttf", "arialbd.ttf", "arial.ttf"] {
            if let Ok(bytes) = std::fs::read(directory.join(font)) {
                options.fontdb_mut().load_font_data(bytes);
            }
        }
    }
    #[cfg(target_os = "linux")]
    {
        for path in [
            "/usr/share/fonts/TTF/DejaVuSans-Bold.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
        ] {
            if let Ok(bytes) = std::fs::read(path) {
                options.fontdb_mut().load_font_data(bytes);
                break;
            }
        }
        // usvg ends an explicit SVG family list with the database serif
        // fallback. The default option alone only covers unstyled text.
        options.fontdb_mut().set_serif_family("DejaVu Sans");
        options.fontdb_mut().set_sans_serif_family("DejaVu Sans");
        options.font_family = "DejaVu Sans".into();
    }
    #[cfg(not(target_os = "linux"))]
    {
        options.font_family = "Arial".into();
    }
    options
}

impl Cache {
    fn pixels(&mut self, view: Panel, labels: &Labels) -> Option<&[u8]> {
        if self
            .frame
            .as_ref()
            .is_none_or(|(last, source, _)| *last != view || *source != labels.source)
        {
            let options = self.options.get_or_insert_with(fonts);
            let svg = match view {
                Panel::Name(field) => field.svg(WIDTH, HEIGHT, super::LEFT, super::TOP),
                Panel::Roles(roles) => artwork::svg(roles, labels),
                Panel::Styles(styles) => styles.svg(),
                Panel::Settings(grid) => grid.svg(WIDTH, HEIGHT, super::LEFT, super::TOP),
            };
            let tree = usvg::Tree::from_str(&svg, options)
                .inspect_err(|error| eprintln!("[selector] Cannot render artwork: {error}"))
                .ok()?;
            let mut image = tiny_skia::Pixmap::new(WIDTH, HEIGHT)?;
            resvg::render(&tree, tiny_skia::Transform::identity(), &mut image.as_mut());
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
        height: HEIGHT,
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
    if destination.is_null() || width != WIDTH || height != HEIGHT || capacity < WIDTH * HEIGHT * 4
    {
        return 0.0;
    }
    let (view, labels) = {
        let input = crate::state();
        let styles = input.lobby.style_prompts;
        let view = input.lobby.view().map(Panel::Roles).or_else(|| {
            (styles != StylePrompts::default() && !input.lobby.transitioning)
                .then_some(Panel::Styles(styles))
        });
        (
            input
                .setup
                .field()
                .map(Panel::Name)
                .or(view)
                .or_else(|| input.settings_art.map(Panel::Settings)),
            input.labels.clone(),
        )
    };
    CACHE.with_borrow_mut(|cache| {
        let Some(view) = view else {
            cache.opened = None;
            return 0.0;
        };
        let Some(bytes) = cache.pixels(view, &labels) else {
            return 0.0;
        };
        // SAFETY: the validated dimensions match the owned RGBA pixmap.
        // The renderer allocation and this thread's cache do not alias.
        unsafe {
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), destination, bytes.len());
        }
        match view {
            Panel::Roles(_) => fade(cache.opened.get_or_insert_with(Instant::now).elapsed()),
            Panel::Name(_) | Panel::Styles(_) | Panel::Settings(_) => {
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
    fn rejects_missing_short_or_mismatched_uploads_before_writing() {
        let mut pixel = [42; 4];
        // SAFETY: The null span has length zero. Both other calls borrow
        // the full four-byte array exclusively until they return.
        unsafe {
            assert_eq!(
                band_selector_rgba(std::ptr::null_mut(), 0, WIDTH, HEIGHT),
                0.0
            );
            assert_eq!(
                band_selector_rgba(pixel.as_mut_ptr(), 4, WIDTH, HEIGHT),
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
            tokens: [None; super::super::PORT_COUNT],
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
        assert_eq!(pixels.len(), (WIDTH * HEIGHT * 4) as usize);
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
