//! The guest UI and DXGI presenter are unavailable during pipeline preparation.
//! Keep the CPU artwork and fonts local to this one synchronous startup pass.
mod backdrop;
mod progress;
use crate::display::Resolution;
use crate::ui_locale::{Labels, LocaleSource};
use progress::status;
use resvg::{tiny_skia, usvg};
use std::time::{Duration, Instant};

const WIDTH: u32 = 1920;
const HEIGHT: u32 = 1080;
const FRAME_INTERVAL: Duration = Duration::from_millis(50);

fn language(configured: Option<&str>, windows_language: u16) -> [u8; 4] {
    // The profile adapter sets PS3_LANG before the frame thread starts.
    // With no profile, follow Sysutil's primary Windows UI language.
    match configured
        .filter(|code| !code.is_empty())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("es" | "3") => *b"esl\0",
        Some("fr" | "2") => *b"fre\0",
        Some("de" | "4") => *b"deu\0",
        Some("it" | "5") => *b"ita\0",
        Some(_) => *b"eng\0",
        None => match windows_language & 0x3ff {
            0x0a => *b"esl\0",
            0x0c => *b"fre\0",
            0x07 => *b"deu\0",
            0x10 => *b"ita\0",
            _ => *b"eng\0",
        },
    }
}

pub(super) struct LoadingScreen {
    pub(super) labels: std::sync::Arc<Labels>,
    fonts: usvg::Options<'static>,
    canvas: Option<Canvas>,
    present: extern "C" fn(*const u8, u32, u32),
    last_update: Option<Instant>,
    painted: Option<usize>,
}

impl LoadingScreen {
    pub(super) fn new(
        windows_language: u16,
        resolution: Resolution,
        present: extern "C" fn(*const u8, u32, u32),
    ) -> Self {
        let source = LocaleSource {
            language: language(std::env::var("PS3_LANG").ok().as_deref(), windows_language),
            ..Default::default()
        };
        Self {
            labels: Labels::new(source).into(),
            fonts: crate::render::ui_fonts(),
            canvas: backdrop::from_disc()
                .or_else(backdrop::fallback)
                .and_then(|image| Canvas::new(image, resolution)),
            present,
            last_update: None,
            painted: None,
        }
    }

    pub(super) fn update(&mut self, done: usize, total: usize) {
        if total == 0 || done >= total {
            return;
        }
        if self
            .last_update
            .is_some_and(|last| last.elapsed() < FRAME_INTERVAL)
        {
            return;
        }
        let percent = (done as u128 * 100 / total as u128) as usize;
        self.paint(Some(percent.max(self.painted.unwrap_or_default())));
        self.last_update = Some(Instant::now());
    }

    pub(super) fn finish(&mut self) {
        self.paint(self.painted.map(|_| 100));
    }

    fn paint(&mut self, percent: Option<usize>) {
        let Some(canvas) = &mut self.canvas else {
            return;
        };
        // A repeated percentage still pumps window messages during long compiles.
        if percent.is_none() || self.painted != percent {
            let svg = status(&self.labels, percent);
            let Ok(tree) = usvg::Tree::from_str(&svg, &self.fonts) else {
                return;
            };
            canvas.draw(&tree);
            self.painted = percent;
        }
        (self.present)(
            canvas.frame.data().as_ptr(),
            canvas.frame.width(),
            canvas.frame.height(),
        );
    }
}

struct Canvas {
    frame: tiny_skia::Pixmap,
    strip: tiny_skia::Pixmap,
    backdrop: tiny_skia::Pixmap,
    region: tiny_skia::IntRect,
    transform: tiny_skia::Transform,
}

impl Canvas {
    const TOP: i32 = 84;
    const LEFT: i32 = 480;

    fn new(image: tiny_skia::Pixmap, resolution: Resolution) -> Option<Self> {
        let [width, height] = resolution.size();
        let scale = width as f32 / WIDTH as f32;
        let transform = tiny_skia::Transform::from_scale(scale, scale);
        let mut frame = if width == WIDTH {
            image
        } else {
            let mut resized = tiny_skia::Pixmap::new(width, height)?;
            let paint = tiny_skia::PixmapPaint {
                quality: tiny_skia::FilterQuality::Bilinear,
                ..Default::default()
            };
            resized.draw_pixmap(0, 0, image.as_ref(), &paint, transform, None);
            resized
        };
        let region = tiny_skia::IntRect::from_xywh(
            (Self::LEFT as f32 * scale).round() as i32,
            (Self::TOP as f32 * scale).round() as i32,
            width / 2,
            height / 6,
        )?;
        let backdrop = frame.clone_rect(region)?;
        swap_channels(&mut frame);
        Some(Self {
            frame,
            region,
            transform,
            strip: backdrop.clone(),
            backdrop,
        })
    }

    fn draw(&mut self, status: &usvg::Tree) {
        self.strip.data_mut().copy_from_slice(self.backdrop.data());
        resvg::render(status, self.transform, &mut self.strip.as_mut());
        swap_channels(&mut self.strip);
        self.frame.draw_pixmap(
            self.region.x(),
            self.region.y(),
            self.strip.as_ref(),
            &Default::default(),
            tiny_skia::Transform::identity(),
            None,
        );
    }
}

fn swap_channels(image: &mut tiny_skia::Pixmap) {
    for pixel in image.data_mut().as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
}

#[cfg(test)]
mod tests;
