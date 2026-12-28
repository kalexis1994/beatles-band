//! Enumerate only while the audio page is open. Keep device calls off the
//! render thread and retain the last good list during a slow scan.
use std::{
    sync::mpsc,
    time::{Duration, Instant},
};

type Devices = Vec<(String, String)>;

#[derive(Default)]
pub(crate) struct Outputs {
    pub devices: Devices,
    scan: Option<mpsc::Receiver<Devices>>,
    next: Option<Instant>,
}

impl Outputs {
    pub fn refresh(&mut self) {
        let now = Instant::now();
        if let Some(scan) = &self.scan {
            match scan.try_recv() {
                Ok(devices) => self.devices = devices,
                Err(mpsc::TryRecvError::Empty) => return,
                Err(mpsc::TryRecvError::Disconnected) => {}
            }
            self.scan = None;
        }
        if self.next.is_some_and(|next| now < next) {
            return;
        }
        self.next = Some(now + Duration::from_secs(2));
        let (tx, rx) = mpsc::channel();
        match std::thread::Builder::new()
            .name("audio-outputs".into())
            .spawn(move || match enumerate() {
                Ok(mut devices) => {
                    devices.sort();
                    devices.dedup_by(|a, b| a.0 == b.0);
                    let _ = tx.send(devices);
                }
                Err(e) => eprintln!("[audio] Cannot enumerate outputs: {e}"),
            }) {
            Ok(_) => self.scan = Some(rx),
            Err(e) => eprintln!("[audio] Cannot start output scan: {e}"),
        }
    }
}

#[cfg(windows)]
fn enumerate() -> Result<Devices, String> {
    use cpal::traits::{DeviceTrait, HostTrait};
    let host = cpal::host_from_id(cpal::HostId::Wasapi).map_err(|e| e.to_string())?;
    let outputs = host.output_devices().map_err(|e| e.to_string())?;
    Ok(outputs
        .filter_map(|device| {
            Some((
                device.id().ok()?.id().to_owned(),
                device.description().ok()?.name().to_owned(),
            ))
        })
        .collect())
}

#[cfg(all(target_os = "linux", not(test)))]
fn enumerate() -> Result<Devices, String> {
    Ok(super::backend::sdl_outputs())
}

#[cfg(all(target_os = "linux", test))]
fn enumerate() -> Result<Devices, String> {
    Ok(Vec::new())
}
