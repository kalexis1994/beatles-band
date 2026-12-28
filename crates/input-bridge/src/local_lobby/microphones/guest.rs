//! BLES00532 imports for 48 kHz mono microphone input. The device number
//! returned by registration remains bound to the same physical source.
use super::{Discovery, LIMIT};
use microphone_input::{EndpointId, Preview};

const MISSING: i32 = 0x80140104u32 as i32;
const INVALID: i32 = 0x80140103u32 as i32;
const RECORD: usize = 224;
const FORMAT: [u8; 8] = [1, 2, 16, 1, 0, 0, 0xbb, 0x80];

#[derive(Default)]
pub(super) struct Devices {
    registered: [Option<Device>; LIMIT],
}

impl Devices {
    pub(super) fn ids(&self) -> [Option<EndpointId>; LIMIT] {
        self.registered
            .each_ref()
            .map(|slot| slot.as_ref().map(|device| device.id))
    }

    pub(super) fn active(&self) -> impl Iterator<Item = EndpointId> + '_ {
        self.registered
            .iter()
            .flatten()
            .filter(|d| d.running)
            .map(|d| d.id)
    }
}

struct Device {
    id: EndpointId,
    open: bool,
    running: bool,
    reported: bool,
}

fn describe(record: &mut [u8], endpoint: EndpointId, index: usize) {
    record[..4].copy_from_slice(&[3, 1, 1, index as u8]);
    record[16..24].copy_from_slice(&endpoint.0.to_be_bytes());
    record[24..32].copy_from_slice(&endpoint.0.to_be_bytes());
    let name = format!("USB Microphone {:016x}", endpoint.0);
    record[32..32 + name.len()].copy_from_slice(name.as_bytes());
    record[96..100].copy_from_slice(&[0, 1, 0, 0x20]);
}

impl Discovery {
    pub(crate) fn call(
        &mut self,
        settings: &crate::audio::Settings,
        nid: u32,
        first: u64,
        capacity: u32,
        write: impl FnOnce(&[u8]) -> bool,
    ) -> i32 {
        let selected: &[EndpointId] = match &self.preview {
            Preview::Selected(inputs) => inputs,
            _ => &[],
        };
        let input = |id| {
            self.inventory
                .inputs
                .iter()
                .find(|i| i.endpoint.id == id && i.error.is_none() && selected.contains(&id))
        };
        let index = first as u32 as usize;
        let devices = &mut self.devices.registered;
        match nid {
            0x8325e02d | 0xeb6c50fb => return 0,
            0xc6328caa => {
                *devices = Default::default();
                return 0;
            }
            0x65bf9ea3 => {
                if !(1..=8).contains(&index) {
                    return INVALID;
                }
                let mut records = [0; RECORD * 8];
                let mut count = 0;
                for &id in selected
                    .iter()
                    .filter(|&&id| input(id).is_some())
                    .take(index.min(LIMIT))
                {
                    describe(&mut records[count * RECORD..], id, count);
                    count += 1;
                }
                if count == 0 {
                    return 0;
                }
                return if write(&records[..index * RECORD]) {
                    count as i32
                } else {
                    INVALID
                };
            }
            0xeb6fcff1 => {
                let id = EndpointId(first);
                if input(id).is_none() {
                    return MISSING;
                }
                if let Some(slot) = devices
                    .iter()
                    .position(|d| d.as_ref().is_some_and(|d| d.id == id))
                {
                    return slot as i32;
                }
                let Some(slot) = devices.iter().position(Option::is_none) else {
                    return MISSING;
                };
                devices[slot] = Some(Device {
                    id,
                    open: false,
                    running: false,
                    reported: false,
                });
                return slot as i32;
            }
            _ => {}
        }
        let Some(slot) = devices.get_mut(index) else {
            return if matches!(nid, 0x1b42101b | 0x186cb1fb) {
                0
            } else {
                MISSING
            };
        };
        if nid == 0xfa6bcc17 {
            *slot = None;
            return 0;
        }
        let source = slot.as_ref().and_then(|d| input(d.id));
        if nid == 0x1b42101b {
            return i32::from(source.is_some());
        }
        if nid == 0x186cb1fb {
            return i32::from(slot.as_ref().is_some_and(|d| d.open));
        }
        let Some(device) = slot else {
            return MISSING;
        };
        match nid {
            0x05709bbf if source.is_some() => {
                device.open = true;
                0
            }
            0x8d229f8e => {
                device.open = false;
                device.running = false;
                0
            }
            0xdd724314 if device.open && source.is_some() => {
                device.running = true;
                0
            }
            0xfcfaf246 => {
                device.running = false;
                0
            }
            0xb2c16321 => 0,
            0xa52d2ae4 => {
                if write(&1u32.to_be_bytes()) {
                    0
                } else {
                    INVALID
                }
            }
            0x4e0b69ee if device.open => {
                if write(&FORMAT) {
                    0
                } else {
                    INVALID
                }
            }
            0x72165a7f if device.running => {
                let Some(source) = source else {
                    return 0;
                };
                let mut buffer = [0u8; 9600];
                let limit = (capacity as usize).min(buffer.len());
                let size = source.read_pcm(&mut buffer[..limit]);
                if size == 0 {
                    return 0;
                }
                settings.apply_volume(device.id, &mut buffer[..size]);
                if !write(&buffer[..size]) {
                    return INVALID;
                }
                if !device.reported && crate::local_lobby::trace_enabled() {
                    eprintln!("[mic] first PCM delivery device={index} bytes={size}");
                    device.reported = true;
                }
                size as i32
            }
            _ => MISSING,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enumeration_preserves_device_identity_and_rejects_missing_inputs() {
        let mut record = [0; RECORD];
        let id = EndpointId(0x8123_4567_8901_2345);
        describe(&mut record, id, 2);
        assert_eq!(&record[..4], &[3, 1, 1, 2]);
        assert_eq!(&record[16..24], &id.0.to_be_bytes());
        assert_eq!(&record[24..32], &id.0.to_be_bytes());
        assert_eq!(&record[32..63], b"USB Microphone 8123456789012345");
        assert_eq!(&record[96..100], &[0, 1, 0, 32]);
        let mut mic = Discovery::default();
        let settings = crate::audio::Settings::default();
        assert_eq!(
            mic.call(&settings, 0x65bf9ea3, 9, 0, |_| unreachable!()),
            INVALID
        );
        assert_eq!(mic.call(&settings, 0x65bf9ea3, 8, 0, |_| unreachable!()), 0);
        assert_eq!(
            mic.call(&settings, 0xeb6fcff1, id.0, 0, |_| unreachable!()),
            MISSING
        );
        assert_eq!(
            mic.call(&settings, 0x72165a7f, 3, 24576, |_| unreachable!()),
            MISSING
        );
        assert_eq!(mic.call(&settings, 0x1b42101b, 3, 0, |_| unreachable!()), 0);
    }
}
