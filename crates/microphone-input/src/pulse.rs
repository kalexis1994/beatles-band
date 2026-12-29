//! SteamOS exposes PipeWire sources through the PulseAudio server. Keep
//! stream routing pinned so a lost microphone never silently switches singers.
use crate::{Endpoint, EndpointId, Meter, worker::Driver};
use pulse::callbacks::ListResult;
use pulse::context::{self, Context};
use pulse::mainloop::standard::Mainloop;
use pulse::stream::{self, PeekResult, Stream};
use pulse::{def::BufferAttr, sample};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};
use xxhash_rust::xxh3::xxh3_64;

pub(crate) struct Host {
    context: Context,
    events: Mainloop,
}

pub(crate) struct Source {
    key: String,
    channels: u8,
    index: u32,
}

pub(crate) struct Capture {
    stream: Stream,
    source: u32,
    meter: Arc<Meter>,
    opened: Instant,
}

const RATE: u32 = 48_000;
const TIMEOUT: Duration = Duration::from_secs(2);

impl Host {
    pub fn connect() -> Result<Self, String> {
        let events = Mainloop::new().ok_or("Cannot create audio event loop")?;
        let mut context =
            Context::new(&events, "The Beatle Band").ok_or("Cannot create audio context")?;
        context
            .connect(None, context::FlagSet::NOAUTOSPAWN, None)
            .map_err(|e| format!("{e}"))?;
        let mut host = Self { context, events };
        host.wait_until(|host| host.context.get_state() == context::State::Ready)?;
        Ok(host)
    }

    fn wait_until(&mut self, done: impl Fn(&Self) -> bool) -> Result<(), String> {
        let deadline = Instant::now() + TIMEOUT;
        while !done(self) {
            self.pump()?;
            if Instant::now() >= deadline {
                return Err("Audio server did not respond".into());
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        Ok(())
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        self.context.disconnect();
    }
}

impl Driver for Host {
    type Device = Source;
    type Stream = Capture;

    fn enumerate(&mut self) -> Result<Vec<(Endpoint, Source)>, String> {
        let sources = Rc::new(RefCell::new(Vec::new()));
        let output = sources.clone();
        let complete = Rc::new(std::cell::Cell::new(None));
        let result = complete.clone();
        let operation = self
            .context
            .introspect()
            .get_source_info_list(move |item| match item {
                ListResult::Item(info) => {
                    if info.monitor_of_sink.is_some() {
                        return;
                    }
                    let Some(key) = info.name.as_deref() else {
                        return;
                    };
                    let channels = info.sample_spec.channels;
                    let endpoint = Endpoint {
                        id: EndpointId(xxh3_64(key.as_bytes())),
                        name: info.description.as_deref().unwrap_or(key).to_owned(),
                        channels: u16::from(channels),
                    };
                    output.borrow_mut().push((
                        endpoint,
                        Source {
                            key: key.to_owned(),
                            channels,
                            index: info.index,
                        },
                    ));
                }
                ListResult::End => result.set(Some(true)),
                ListResult::Error => result.set(Some(false)),
            });
        self.wait_until(|_| complete.get().is_some())?;
        drop(operation);
        if complete.get() != Some(true) {
            return Err("Could not enumerate audio inputs".into());
        }
        Ok(sources.take())
    }

    fn open(&mut self, device: Source, meter: Arc<Meter>) -> Result<Capture, String> {
        let spec = sample::Spec {
            format: sample::Format::F32le,
            rate: RATE,
            channels: device.channels,
        };
        let mut stream = Stream::new(&mut self.context, "Microphone level", &spec, None)
            .ok_or("Cannot create capture stream")?;
        let attr = BufferAttr {
            maxlength: u32::MAX,
            tlength: u32::MAX,
            prebuf: u32::MAX,
            minreq: u32::MAX,
            fragsize: RATE / 100 * u32::from(device.channels) * 4,
        };
        stream
            .connect_record(
                Some(&device.key),
                Some(&attr),
                stream::FlagSet::DONT_MOVE | stream::FlagSet::ADJUST_LATENCY,
            )
            .map_err(|e| format!("{e}"))?;
        Ok(Capture {
            stream,
            source: device.index,
            meter,
            opened: Instant::now(),
        })
    }

    fn pump(&mut self) -> Result<(), String> {
        if !self.events.iterate(false).is_success()
            || matches!(
                self.context.get_state(),
                context::State::Failed | context::State::Terminated
            )
        {
            return Err("Lost connection to audio server".into());
        }
        Ok(())
    }

    fn check(input: &mut Capture) -> Result<(), String> {
        match input.stream.get_state() {
            stream::State::Creating if input.opened.elapsed() < TIMEOUT => return Ok(()),
            stream::State::Ready if input.stream.get_device_index() == Some(input.source) => {}
            _ => return Err("Audio source unavailable".into()),
        }
        // Bound one turn so a busy source cannot starve another singer.
        for _ in 0..16 {
            match input.stream.peek().map_err(|e| format!("{e}"))? {
                PeekResult::Empty => break,
                PeekResult::Hole(bytes) => input.meter.write(bytes / 4, RATE, |_| 0.0),
                PeekResult::Data(bytes) => {
                    input.meter.write(bytes.len() / 4, RATE, |index| {
                        let offset = index * 4;
                        f32::from_le_bytes([
                            bytes[offset],
                            bytes[offset + 1],
                            bytes[offset + 2],
                            bytes[offset + 3],
                        ])
                    });
                }
            }
            input.stream.discard().map_err(|e| format!("{e}"))?;
        }
        Ok(())
    }

    fn interval(capturing: bool) -> Duration {
        Duration::from_millis(if capturing { 4 } else { 750 })
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        let _ = self.stream.disconnect();
    }
}
