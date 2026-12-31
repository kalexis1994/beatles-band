//! Windows transport for the allowlisted PS3-style USB guitar interfaces.
//! Blocking reads and receiver setup run outside both the pad and UI locks.
use crate::guitar::{Model, Player, Snapshot};
use sdl3_sys::everything::*;
use std::{
    ffi::CString,
    ptr::NonNull,
    sync::{Arc, Mutex, mpsc},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

pub(super) fn receiver(id: SDL_JoystickID) -> Option<(Model, u16, u16)> {
    // SAFETY: SDL validates the ID, including a device removed during the scan.
    let (vendor, product) = unsafe {
        (
            SDL_GetJoystickVendorForID(id),
            SDL_GetJoystickProductForID(id),
        )
    };
    Some((Model::identify(vendor, product)?, vendor, product))
}

pub(super) struct Guitar {
    pub style: input_prompts::guitar::Style,
    state: Arc<Mutex<Player>>,
    stop: mpsc::Sender<()>,
    worker: Option<JoinHandle<()>>,
}

impl Guitar {
    pub(super) fn open(
        id: SDL_JoystickID,
        model: Model,
        vendor: u16,
        product: u16,
    ) -> Option<Self> {
        // SAFETY: copy SDL's temporary path before any subsequent SDL calls.
        let path = unsafe {
            let path = SDL_GetJoystickPathForID(id);
            if path.is_null() {
                return None;
            }
            std::ffi::CStr::from_ptr(path).to_owned()
        };
        let device = Device::open(path, vendor, product)?;
        let state = Arc::new(Mutex::new(Player::default()));
        let shared = state.clone();
        let (stop, quit) = mpsc::channel();
        let worker = thread::Builder::new()
            .name("guitar-hid".into())
            .spawn(move || {
                if !device.listen(model, vendor, &shared, quit) {
                    eprintln!("[guitar] Lost input for {model:?} ({vendor:04x}:{product:04x})");
                }
            })
            .ok()?;
        use input_prompts::guitar::Style;
        let style = match model {
            Model::RockBand => Style::RockBand,
            Model::GuitarHero => Style::GuitarHero,
            Model::Live => Style::Live,
            Model::Mustang => Style::Mustang,
            Model::Squier => Style::Squier,
        };
        Some(Self {
            style,
            state,
            stop,
            worker: Some(worker),
        })
    }
    pub(super) fn connected(&self) -> bool {
        self.worker
            .as_ref()
            .is_some_and(|thread| !thread.is_finished())
    }
    pub(super) fn snapshot(&self, consume: bool) -> Snapshot {
        if !self.connected() {
            return Snapshot::default();
        }
        let Ok(mut state) = self.state.lock() else {
            return Snapshot::default();
        };
        if consume {
            state.poll(Instant::now())
        } else {
            state.latest()
        }
    }
}

impl Drop for Guitar {
    fn drop(&mut self) {
        let _ = self.stop.send(());
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}

struct Device(NonNull<SDL_hid_device>);
// SAFETY: exclusive ownership moves to one reader thread. No other thread
// uses the handle and the registry joins the reader before shutting SDL down.
unsafe impl Send for Device {}
impl Drop for Device {
    fn drop(&mut self) {
        // SAFETY: one successful open owns one close, even on early return.
        unsafe {
            SDL_hid_close(self.0.as_ptr());
        }
    }
}

impl Device {
    fn open(path: CString, vendor: u16, product: u16) -> Option<Self> {
        // SAFETY: the owned path is NUL terminated. The device owns the info
        // pointer. Check the actual opened interface before any feature writes.
        unsafe {
            let device = Self(NonNull::new(SDL_hid_open_path(path.as_ptr()))?);
            let info = SDL_hid_get_device_info(device.0.as_ptr()).as_ref()?;
            (info.vendor_id == vendor
                && info.product_id == product
                && info.usage_page == 1
                && matches!(info.usage, 4 | 5))
            .then_some(device)
        }
    }

    fn listen(
        &self,
        model: Model,
        vendor: u16,
        state: &Mutex<Player>,
        quit: mpsc::Receiver<()>,
    ) -> bool {
        let handle = self.0.as_ptr();
        // The PS3 Pro interface only sends string telemetry in instrument mode.
        if vendor == 0x12ba && matches!(model, Model::Mustang | Model::Squier) {
            let mut enable = [0u8; 41];
            enable[1..9].copy_from_slice(&[0xe9, 0, 0x89, 0x1b, 0, 0, 0, 2]);
            enable[22] = 0x80;
            enable[27] = 0x89;
            enable[33..35].copy_from_slice(&[0xe9, 1]);
            // SAFETY: report zero plus 40 initialized bytes live through the call.
            if unsafe { SDL_hid_send_feature_report(handle, enable.as_ptr(), enable.len()) } < 0 {
                return false;
            }
        }
        let mut keep_alive = Instant::now();
        let mut buffer = [0u8; 64];
        let mut malformed_since = None;
        while matches!(quit.try_recv(), Err(mpsc::TryRecvError::Empty)) {
            if model == Model::Live && Instant::now() >= keep_alive {
                // Live receivers otherwise suppress frets during a strum.
                let packet = [0u8, 2, 8, 32, 0, 0, 0, 0, 0];
                // SAFETY: the packet includes the zero report ID and stays live.
                if unsafe { SDL_hid_write(handle, packet.as_ptr(), packet.len()) } < 0 {
                    return false;
                }
                keep_alive = Instant::now() + Duration::from_secs(8);
            }
            // SAFETY: one reader owns this device and provides a writable buffer.
            let count =
                unsafe { SDL_hid_read_timeout(handle, buffer.as_mut_ptr(), buffer.len(), 8) };
            let now = Instant::now();
            if count == 0 && malformed_since.is_none() {
                continue;
            }
            let Some(bytes) = buffer.get(..count as usize) else {
                return false;
            };
            let Ok(mut player) = state.lock() else {
                return false;
            };
            // A transient setup packet must not evict a working receiver.
            // Bound the grace period even if no valid release ever arrives.
            if count > 0 && player.push(model, bytes, now) {
                malformed_since = None;
            } else if now.duration_since(*malformed_since.get_or_insert(now))
                >= Duration::from_millis(100)
            {
                return false;
            }
        }
        true
    }
}
