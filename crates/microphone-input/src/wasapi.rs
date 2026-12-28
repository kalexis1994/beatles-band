//! WASAPI endpoint IDs survive changes in device ordering and display names.
use crate::{Endpoint, EndpointId, Meter, worker::Driver};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat, SizedSample};
use std::sync::{Arc, mpsc};
use std::time::Duration;
use xxhash_rust::xxh3::xxh3_64;

pub(crate) struct Host(cpal::Host);

pub(crate) struct Capture {
    _stream: cpal::Stream,
    errors: mpsc::Receiver<cpal::Error>,
}

impl Host {
    pub fn connect() -> Result<Self, String> {
        cpal::host_from_id(cpal::HostId::Wasapi)
            .map(Self)
            .map_err(|e| e.to_string())
    }
}

impl Driver for Host {
    type Device = (cpal::Device, cpal::SupportedStreamConfig);
    type Stream = Capture;

    fn enumerate(&mut self) -> Result<Vec<(Endpoint, Self::Device)>, String> {
        let inputs = self.0.input_devices().map_err(|e| e.to_string())?;
        Ok(inputs
            .filter_map(|device| {
                let key = device.id().ok()?;
                let config = device.default_input_config().ok()?;
                let name = device.description().ok()?.name().to_owned();
                let endpoint = Endpoint {
                    id: EndpointId(xxh3_64(key.id().as_bytes())),
                    name,
                    channels: config.channels(),
                };
                Some((endpoint, (device, config)))
            })
            .collect())
    }

    fn open(
        &mut self,
        (device, format): Self::Device,
        meter: Arc<Meter>,
    ) -> Result<Capture, String> {
        let config = format.config();
        match format.sample_format() {
            SampleFormat::F32 => capture::<f32>(device, config, meter),
            SampleFormat::I16 => capture::<i16>(device, config, meter),
            SampleFormat::I24 => capture::<cpal::I24>(device, config, meter),
            SampleFormat::I32 => capture::<i32>(device, config, meter),
            SampleFormat::U8 => capture::<u8>(device, config, meter),
            other => Err(format!("Unsupported WASAPI input format {other}")),
        }
    }

    fn pump(&mut self) -> Result<(), String> {
        Ok(())
    }
    fn check(stream: &mut Capture) -> Result<(), String> {
        match stream.errors.try_recv() {
            Ok(error) => Err(error.to_string()),
            Err(mpsc::TryRecvError::Disconnected) => Err("Capture thread stopped".into()),
            Err(mpsc::TryRecvError::Empty) => Ok(()),
        }
    }
    fn interval(capturing: bool) -> Duration {
        Duration::from_millis(if capturing { 100 } else { 750 })
    }
}

fn capture<T: SizedSample>(
    device: cpal::Device,
    config: cpal::StreamConfig,
    meter: Arc<Meter>,
) -> Result<Capture, String>
where
    f32: FromSample<T>,
{
    let (sender, errors) = mpsc::sync_channel(1);
    let rate = config.sample_rate;
    let stream = device
        .build_input_stream(
            config,
            move |buffer: &[T], _| meter.write(buffer.len(), rate, |i| f32::from_sample(buffer[i])),
            move |error| {
                // WASAPI reports a gap with DATA_DISCONTINUITY and immediately
                // supplies the next packet. The stream and endpoint remain valid.
                if requires_reopen(&error) {
                    let _ = sender.try_send(error);
                }
            },
            Some(Duration::from_secs(2)),
        )
        .map_err(|e| e.to_string())?;
    stream.play().map_err(|e| e.to_string())?;
    Ok(Capture {
        _stream: stream,
        errors,
    })
}

fn requires_reopen(error: &cpal::Error) -> bool {
    error.kind() != cpal::ErrorKind::Xrun
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capture_gap_preserves_the_device_but_removal_reopens_it() {
        assert!(!requires_reopen(&cpal::ErrorKind::Xrun.into()));
        assert!(requires_reopen(&cpal::ErrorKind::DeviceNotAvailable.into()));
    }
}
