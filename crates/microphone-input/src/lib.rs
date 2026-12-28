//! Host audio input discovery and level metering.
mod level;
mod pcm;
#[cfg(windows)]
#[path = "wasapi.rs"]
mod platform;
#[cfg(target_os = "linux")]
#[path = "pulse.rs"]
mod platform;
mod worker;

pub use level::Level;
use level::Meter;
use std::sync::{Arc, Mutex, mpsc};
use std::thread::{self, JoinHandle};

/// Stable across scans and reconnects when the host retains its device key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct EndpointId(pub u64);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Endpoint {
    pub id: EndpointId,
    pub name: String,
    pub channels: u16,
}

#[derive(Default, Clone, Debug, PartialEq, Eq)]
pub enum Preview {
    #[default]
    Off,
    Selected(Vec<EndpointId>),
    All,
}

impl Preview {
    fn includes(&self, id: EndpointId) -> bool {
        match self {
            Self::Off => false,
            Self::Selected(inputs) => inputs.contains(&id),
            Self::All => true,
        }
    }
}

pub struct Input {
    pub endpoint: Endpoint,
    pub error: Option<String>,
    meter: Option<Arc<Meter>>,
}

impl Input {
    /// Drain recent mono capture for the game as big-endian 48 kHz signed PCM.
    pub fn read_pcm(&self, destination: &mut [u8]) -> usize {
        self.meter
            .as_ref()
            .map_or(0, |meter| meter.read_pcm(destination))
    }

    /// Zero-based channel. None means no recent samples, distinct from silence.
    pub fn level(&self, channel: u16) -> Option<Level> {
        self.meter.as_ref()?.read(channel)
    }
}

#[derive(Default)]
pub struct Inventory {
    pub inputs: Vec<Input>,
    pub error: Option<String>,
}

type Shared = Arc<Mutex<Arc<Inventory>>>;

/// Owns one background thread. Device handles never cross into the UI.
pub struct Service {
    inventory: Shared,
    commands: mpsc::Sender<Option<Preview>>,
    worker: Option<JoinHandle<()>>,
}

impl Service {
    /// Discovery starts immediately. Capture requires an explicit preview request.
    pub fn start() -> std::io::Result<Self> {
        let inventory = Shared::default();
        let writer = inventory.clone();
        let (commands, receiver) = mpsc::channel();
        let worker = thread::Builder::new()
            .name("microphone-input".into())
            .spawn(move || worker::run(writer, receiver))?;
        Ok(Self {
            inventory,
            commands,
            worker: Some(worker),
        })
    }

    /// Reuse the preceding snapshot if publication is in progress.
    pub fn latest(&self) -> Option<Arc<Inventory>> {
        self.inventory.try_lock().ok().map(|value| value.clone())
    }

    pub fn preview(&self, request: Preview) -> std::io::Result<()> {
        self.commands.send(Some(request)).map_err(|_| {
            std::io::Error::new(std::io::ErrorKind::BrokenPipe, "Microphone worker stopped")
        })
    }
}

impl Drop for Service {
    fn drop(&mut self) {
        let _ = self.commands.send(None);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
