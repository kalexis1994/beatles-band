//! One paint request in flight. The presentation thread never waits for
//! SVG layout, process metrics, font loading or preference writes.
use super::{Snapshot, art, resources, settings::Settings};
use resvg::tiny_skia::Pixmap;
use std::sync::mpsc::{self, Receiver, Sender};

enum Request {
    Save(Settings),
    Paint(Snapshot),
}

pub(super) struct Image {
    pub mode: super::Mode,
    pub output: [u32; 2],
    pub pixels: Pixmap,
}

pub(super) struct Worker {
    sender: Sender<Request>,
    images: Receiver<Option<Image>>,
    pub busy: bool,
}

impl Worker {
    pub fn start() -> Option<Self> {
        let (sender, requests) = mpsc::channel();
        let (completed, images) = mpsc::channel();
        std::thread::Builder::new()
            .name("performance-panel".into())
            .spawn(move || {
                let mut fonts = None;
                let mut previous = None;
                while let Ok(request) = requests.recv() {
                    match request {
                        Request::Save(settings) => {
                            if let Err(error) = settings.save() {
                                eprintln!("[performance] Cannot save settings: {error}");
                            }
                        }
                        Request::Paint(snapshot) => {
                            let resources = resources::sample(&mut previous);
                            let pixels = art::paint(
                                &snapshot,
                                resources,
                                fonts.get_or_insert_with(crate::render::ui_fonts),
                            );
                            let image = pixels.map(|pixels| Image {
                                mode: snapshot.settings.mode,
                                output: snapshot.output,
                                pixels,
                            });
                            if completed.send(image).is_err() {
                                break;
                            }
                        }
                    }
                }
            })
            .map_err(|error| eprintln!("[performance] Cannot start panel worker: {error}"))
            .ok()?;
        Some(Self {
            sender,
            images,
            busy: false,
        })
    }

    pub fn save(&self, settings: Settings) {
        let _ = self.sender.send(Request::Save(settings));
    }

    pub fn paint(&mut self, snapshot: Snapshot) {
        self.busy = self.sender.send(Request::Paint(snapshot)).is_ok();
    }

    pub fn poll(&mut self) -> Option<Image> {
        let image = self.images.try_recv().ok()?;
        self.busy = false;
        image
    }
}
