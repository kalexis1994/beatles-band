use crate::{Endpoint, EndpointId, Input, Inventory, Meter, Preview, Shared, platform};
use std::collections::BTreeMap;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

const SCAN: Duration = Duration::from_millis(750);
const RETRY: Duration = Duration::from_secs(3);

pub(crate) trait Driver: Sized {
    type Device;
    type Stream;
    fn enumerate(&mut self) -> Result<Vec<(Endpoint, Self::Device)>, String>;
    fn open(&mut self, device: Self::Device, meter: Arc<Meter>) -> Result<Self::Stream, String>;
    fn pump(&mut self) -> Result<(), String>;
    fn check(stream: &mut Self::Stream) -> Result<(), String>;
    fn interval(capturing: bool) -> Duration;
}

struct Entry<S> {
    input: Input,
    stream: Option<S>,
    retry: Option<Instant>,
}

impl<S> Entry<S> {
    fn new(endpoint: Endpoint) -> Self {
        Self {
            input: Input {
                endpoint,
                meter: None,
                error: None,
            },
            stream: None,
            retry: None,
        }
    }

    fn fail(&mut self, now: Instant, problem: String) {
        self.stream = None;
        self.input.meter = None;
        self.input.error = Some(problem);
        self.retry = Some(now + RETRY);
    }
}

type Entries<S> = BTreeMap<EndpointId, Entry<S>>;

fn discover<D: Driver>(
    driver: &mut D,
    entries: &mut Entries<D::Stream>,
    preview: &Preview,
    now: Instant,
) -> Result<bool, String> {
    let mut next = BTreeMap::new();
    let mut changed = false;
    for (endpoint, device) in driver.enumerate()? {
        let id = endpoint.id;
        if endpoint.channels == 0 || next.contains_key(&id) {
            continue;
        }
        let selected = preview.includes(id);
        let mut entry = match entries.remove(&id) {
            Some(previous)
                if previous.input.endpoint == endpoint
                    && selected == (previous.stream.is_some() || previous.retry.is_some()) =>
            {
                previous
            }
            _ => {
                changed = true;
                Entry::new(endpoint)
            }
        };
        if selected && entry.stream.is_none() && entry.retry.is_none_or(|after| now >= after) {
            let meter = Arc::new(Meter::new(entry.input.endpoint.channels));
            match driver.open(device, meter.clone()) {
                Ok(stream) => {
                    entry.stream = Some(stream);
                    entry.input.meter = Some(meter);
                    entry.input.error = None;
                    entry.retry = None;
                }
                Err(error) => entry.fail(now, error),
            }
            changed = true;
        }
        next.insert(id, entry);
    }
    changed |= !entries.is_empty();
    *entries = next;
    Ok(changed)
}

fn publish(output: &Shared, entries: &Entries<platform::Capture>, error: Option<String>) {
    let inputs = entries
        .values()
        .map(|entry| Input {
            endpoint: entry.input.endpoint.clone(),
            meter: entry.input.meter.clone(),
            error: entry.input.error.clone(),
        })
        .collect();
    if let Ok(mut latest) = output.lock() {
        *latest = Arc::new(Inventory { inputs, error });
    }
}

pub(crate) fn run(output: Shared, requests: mpsc::Receiver<Option<Preview>>) {
    let mut preview = Preview::Off;
    loop {
        match session(&output, &requests, &mut preview) {
            Ok(()) => return,
            Err(error) => publish(&output, &Entries::new(), Some(error)),
        }
        match requests.recv_timeout(RETRY) {
            Ok(Some(request)) => preview = request,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            _ => return,
        }
    }
}

fn session(
    output: &Shared,
    requests: &mpsc::Receiver<Option<Preview>>,
    preview: &mut Preview,
) -> Result<(), String> {
    let mut driver = platform::Host::connect()?;
    // Streams are dropped before their owning audio context, even on failure.
    let mut entries = Entries::new();
    let mut scan = Instant::now();
    let mut dirty = true;
    loop {
        let now = Instant::now();
        driver.pump()?;
        for entry in entries.values_mut() {
            if let Some(stream) = &mut entry.stream
                && let Err(error) = platform::Host::check(stream)
            {
                entry.fail(now, error);
                dirty = true;
            }
        }
        if now >= scan {
            dirty |= discover(&mut driver, &mut entries, preview, now)?;
            scan = now + SCAN;
        }
        if dirty {
            publish(output, &entries, None);
            dirty = false;
        }
        let capturing = entries.values().any(|entry| entry.stream.is_some());
        let wait =
            platform::Host::interval(capturing).min(scan.saturating_duration_since(Instant::now()));
        match requests.recv_timeout(wait) {
            Ok(Some(request)) if *preview != request => {
                *preview = request;
                scan = Instant::now();
            }
            Ok(Some(_)) | Err(mpsc::RecvTimeoutError::Timeout) => {}
            _ => return Ok(()),
        }
    }
}

#[cfg(test)]
mod tests;
