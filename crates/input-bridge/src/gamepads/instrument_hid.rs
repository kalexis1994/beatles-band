//! Windows transport for the allowlisted PS3-style USB instrument interfaces.
//! Blocking reads and receiver setup run outside both the pad and UI locks.
use crate::{guitar, usb_drums};
use sdl3_sys::everything::*;
use std::{
    ffi::CString,
    ptr::NonNull,
    sync::{Arc, Mutex, mpsc},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

#[derive(Debug, Clone, Copy)]
pub(super) enum Model {
    Guitar(guitar::Model),
    Drums(usb_drums::Model),
}

pub(super) fn receiver(id: SDL_JoystickID) -> Option<(Model, u16, u16)> {
    // SAFETY: SDL validates the ID, including a device removed during the scan.
    let (vendor, product, revision) = unsafe {
        (
            SDL_GetJoystickVendorForID(id),
            SDL_GetJoystickProductForID(id),
            SDL_GetJoystickProductVersionForID(id),
        )
    };
    let model = if let Some(model) = usb_drums::Model::identify(vendor, product, revision) {
        Model::Drums(model)
    } else {
        Model::Guitar(guitar::Model::identify(vendor, product, revision)?)
    };
    Some((model, vendor, product))
}

pub(super) struct Reader<T> {
    state: Arc<Mutex<T>>,
    stop: mpsc::Sender<()>,
    worker: Option<JoinHandle<()>>,
}

impl<T: Send + 'static> Reader<T> {
    pub(super) fn open(
        id: SDL_JoystickID,
        vendor: u16,
        product: u16,
        setup: Option<guitar::Model>,
        player: T,
        push: impl Fn(&mut T, &[u8], Instant) -> bool + Send + 'static,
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
        let state = Arc::new(Mutex::new(player));
        let shared = state.clone();
        let (stop, quit) = mpsc::channel();
        let worker = thread::Builder::new()
            .name("instrument-hid".into())
            .spawn(move || {
                if !device.listen(setup, vendor, quit, |bytes, now| {
                    shared
                        .lock()
                        .is_ok_and(|mut player| push(&mut player, bytes, now))
                }) {
                    eprintln!(
                        "[instrument] Lost input for id={} ({vendor:04x}:{product:04x})",
                        id.0
                    );
                }
            })
            .ok()?;
        Some(Self {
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
    pub(super) fn with_state<R>(&self, read: impl FnOnce(&mut T) -> R) -> Option<R> {
        if !self.connected() {
            return None;
        }
        let mut player = self.state.lock().ok()?;
        Some(read(&mut player))
    }
}

impl<T> Drop for Reader<T> {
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
        setup: Option<guitar::Model>,
        vendor: u16,
        quit: mpsc::Receiver<()>,
        push: impl Fn(&[u8], Instant) -> bool,
    ) -> bool {
        let handle = self.0.as_ptr();
        // The PS3 Pro interface only sends string telemetry in instrument mode.
        if vendor == 0x12ba && matches!(setup, Some(guitar::Model::Mustang | guitar::Model::Squier))
        {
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
            if setup == Some(guitar::Model::Live) && Instant::now() >= keep_alive {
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
            // A transient setup packet must not evict a working receiver.
            // Bound the grace period even if no valid release ever arrives.
            if count > 0 && push(bytes, now) {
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
