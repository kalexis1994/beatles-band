//! The host presentation thread owns the panel, its worker and its preferences.
//! Keep the diagnostic panel outside the guest's render targets and inputs.
mod art;
#[allow(unsafe_code)]
mod bridge;
mod chart;
mod history;
#[cfg(windows)]
#[allow(unsafe_code)]
mod resources;
#[cfg(target_os = "linux")]
#[path = "performance_overlay/compact_resources.rs"]
mod resources;
mod settings;
mod worker;

use history::{History, Summary};
use settings::{Mode, Settings};
use std::{
    cell::RefCell,
    sync::Arc,
    time::{Duration, Instant},
};
use worker::{Image, Worker};

struct Snapshot {
    settings: Settings,
    labels: Arc<crate::ui_locale::Labels>,
    stats: Summary,
    output: [u32; 2],
    hdr: bool,
    vsync: bool,
    pipelines: u32,
    video_bytes: u64,
}

#[derive(Default)]
struct Overlay {
    settings: Settings,
    history: History,
    worker: Option<Worker>,
    image: Option<Image>,
    last_request: Option<Instant>,
}

thread_local! {
    static PANEL: RefCell<Overlay> = RefCell::new(Overlay {
        settings: Settings::load(),
        ..Overlay::default()
    });
}

pub(super) fn visible() -> bool {
    PANEL.with_borrow(|panel| panel.settings.mode != Mode::Off)
}

pub(super) fn set_visible(show: bool) {
    if show != visible() {
        set_mode(if show { Mode::Compact } else { Mode::Off });
    }
}

#[cfg(windows)]
pub(super) fn cycle() -> bool {
    let next = PANEL.with_borrow(|panel| panel.settings.mode.next());
    set_mode(next);
    next != Mode::Off
}

fn set_mode(mode: Mode) {
    PANEL.with_borrow_mut(|panel| {
        if panel.settings.mode == Mode::Off {
            panel.history = History::default();
        }
        panel.settings.mode = mode;
        panel.image = None;
        panel.last_request = None;
        let settings = panel.settings;
        if let Some(worker) = panel.worker() {
            worker.save(settings);
        }
    });
}

impl Overlay {
    fn worker(&mut self) -> Option<&mut Worker> {
        if self.worker.is_none() {
            self.worker = Worker::start();
        }
        self.worker.as_mut()
    }
    fn refresh(&mut self, frame: bridge::Display) {
        let output = [frame.width, frame.height];
        let mode = self.settings.mode;
        let Some(worker) = self.worker() else { return };
        let next = worker.poll();
        let busy = worker.busy;
        if let Some(image) = next
            && image.mode == mode
            && image.output == output
        {
            self.image = Some(image);
        }
        if busy
            || self
                .last_request
                .is_some_and(|t| t.elapsed() < Duration::from_millis(100))
        {
            return;
        }
        let Ok(input) = crate::INPUT.try_lock() else {
            return;
        };
        let labels = input.labels.clone();
        drop(input);
        let Some(stats) = self.history.summary() else {
            return;
        };
        self.last_request = Some(Instant::now());
        if let Some(worker) = &mut self.worker {
            worker.paint(Snapshot {
                settings: self.settings,
                labels,
                stats,
                output,
                hdr: frame.hdr != 0,
                vsync: frame.vsync != 0,
                pipelines: frame.pipelines,
                video_bytes: frame.video_bytes,
            });
        }
    }
}
