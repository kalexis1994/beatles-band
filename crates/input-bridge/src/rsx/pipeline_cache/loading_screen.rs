//! The guest UI and DXGI presenter are unavailable during pipeline preparation.
//! Keep the CPU artwork and fonts local to this one synchronous startup pass.
mod backdrop;
use crate::ui_locale::{Labels, LocaleSource};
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
}

impl LoadingScreen {
    pub(super) fn new(windows_language: u16, present: extern "C" fn(*const u8, u32, u32)) -> Self {
        let source = LocaleSource {
            language: language(std::env::var("PS3_LANG").ok().as_deref(), windows_language),
            ..Default::default()
        };
        Self {
            labels: Labels::new(source).into(),
            fonts: crate::render::ui_fonts(),
            canvas: backdrop::from_disc()
                .or_else(backdrop::fallback)
                .and_then(Canvas::new),
            present,
            last_update: None,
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
        self.paint(Some(done * 100 / total));
        self.last_update = Some(Instant::now());
    }

    pub(super) fn finish(&mut self) {
        self.paint(self.last_update.map(|_| 100));
    }

    fn paint(&mut self, percent: Option<usize>) {
        let Some(canvas) = &mut self.canvas else {
            return;
        };
        let svg = status(&self.labels, percent);
        let Ok(tree) = usvg::Tree::from_str(&svg, &self.fonts) else {
            return;
        };
        // Only rasterize the small changing part of the screen on each update.
        canvas.draw(&tree);
        (self.present)(canvas.frame.data().as_ptr(), WIDTH, HEIGHT);
    }
}

struct Canvas {
    frame: tiny_skia::Pixmap,
    strip: tiny_skia::Pixmap,
    backdrop: tiny_skia::Pixmap,
}

impl Canvas {
    const TOP: i32 = 84;
    const LEFT: i32 = 480;

    fn new(mut image: tiny_skia::Pixmap) -> Option<Self> {
        let rect = tiny_skia::IntRect::from_xywh(Self::LEFT, Self::TOP, 960, 180)?;
        let backdrop = image.clone_rect(rect)?;
        swap_channels(&mut image);
        Some(Self {
            frame: image,
            strip: backdrop.clone(),
            backdrop,
        })
    }

    fn draw(&mut self, status: &usvg::Tree) {
        self.strip.data_mut().copy_from_slice(self.backdrop.data());
        resvg::render(
            status,
            tiny_skia::Transform::identity(),
            &mut self.strip.as_mut(),
        );
        swap_channels(&mut self.strip);
        self.frame.draw_pixmap(
            Self::LEFT,
            Self::TOP,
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

fn status(labels: &Labels, percent: Option<usize>) -> String {
    let title = match percent {
        Some(0..=99) => &labels.pc_prepare_shaders,
        _ => &labels.pc_starting_game,
    };
    let mut svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="960" height="180">
        <g text-anchor="middle" font-family="Arial Black, Arial" font-weight="900">
        <text x="480" y="64" font-size="40" fill="#090a19" opacity=".65">{title}</text>
        <text x="480" y="61" font-size="40" fill="#fff9df">{title}</text>"##
    );
    if let Some(percent) = percent {
        let width = percent * 6;
        svg.push_str(&format!(
            r##"
            <path d="M180 99H780" stroke="#07081b" stroke-width="15" stroke-linecap="round" opacity=".8"/>
            <path d="M180 99H780" stroke="#eee8cd" stroke-width="7" stroke-linecap="round" opacity=".38"/>
            <path d="M180 99h{width}" stroke="#ffe337" stroke-width="7" stroke-linecap="round"/>
            <circle cx="180" cy="99" r="6" fill="#ffe337"/>
            <circle cx="780" cy="99" r="6" fill="#fff9df"/>
            <text x="480" y="151" font-size="30" fill="#ffe337">{percent}%</text>"##
        ));
    }
    svg.push_str("</g></svg>");
    svg
}

#[cfg(test)]
mod tests;
