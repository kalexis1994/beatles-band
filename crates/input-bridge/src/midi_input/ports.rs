//! WinMM device opens and disconnects may block. Keep them off the pad thread.
//! Match the interface path used by the inventory, never the current port index.
use super::{Message, MidiInput, Profiles, decode};
use midir::{MidiInput as Driver, MidiInputConnection};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

type Keys = BTreeSet<String>;
type Packet = (Arc<str>, u8, Message, Instant);

pub(super) struct Ports {
    watch: mpsc::Sender<Keys>,
    packets: mpsc::Receiver<Packet>,
    status: mpsc::Receiver<(Arc<str>, Option<usize>)>,
    overflow: Arc<AtomicBool>,
}

impl Ports {
    pub fn start() -> Option<Self> {
        let (watch, commands) = mpsc::channel();
        let (tx, packets) = mpsc::sync_channel(512);
        let (notify, status) = mpsc::channel();
        let overflow = Arc::new(AtomicBool::new(false));
        let lost = overflow.clone();
        std::thread::Builder::new()
            .name("midi-ports".into())
            .spawn(move || {
                let mut desired = Keys::new();
                let mut live = BTreeMap::<Arc<str>, (usize, MidiInputConnection<()>)>::new();
                loop {
                    match commands.recv_timeout(Duration::from_secs(1)) {
                        Ok(keys) => desired = keys,
                        Err(mpsc::RecvTimeoutError::Disconnected) => return,
                        Err(mpsc::RecvTimeoutError::Timeout) if desired.is_empty() => continue,
                        _ => {}
                    }
                    let Ok(driver) = Driver::new("Band MIDI") else {
                        continue;
                    };
                    let ports: BTreeMap<_, _> = driver
                        .ports()
                        .into_iter()
                        .enumerate()
                        .map(|(index, port)| {
                            let key = format!("interface:{}#1", port.id().to_lowercase());
                            (key, (index + 1, port))
                        })
                        .collect();
                    live.retain(|key, (number, _)| {
                        let Some((current, _)) = ports
                            .get(key.as_ref())
                            .filter(|_| desired.contains(key.as_ref()))
                        else {
                            let _ = notify.send((key.clone(), None));
                            return false;
                        };
                        if number != current {
                            *number = *current;
                            let _ = notify.send((key.clone(), Some(*number)));
                        }
                        true
                    });
                    for key in &desired {
                        if live.contains_key(key.as_str()) {
                            continue;
                        }
                        let Some((number, port)) = ports.get(key) else {
                            continue;
                        };
                        let Ok(driver) = Driver::new("Band MIDI") else {
                            continue;
                        };
                        let source: Arc<str> = Arc::from(key.as_str());
                        let id = source.clone();
                        let sender = tx.clone();
                        let lost = lost.clone();
                        let stream = driver.connect(
                            port,
                            "Band MIDI",
                            move |_, bytes, _| {
                                if let Some((channel, event)) = decode(bytes)
                                    && sender
                                        .try_send((id.clone(), channel, event, Instant::now()))
                                        .is_err()
                                {
                                    lost.store(true, Ordering::Release);
                                }
                            },
                            (),
                        );
                        if let Ok(stream) = stream {
                            eprintln!("[midi] Listening on a configured input");
                            let _ = notify.send((source.clone(), Some(*number)));
                            live.insert(source, (*number, stream));
                        }
                    }
                }
            })
            .map_err(|e| eprintln!("[midi] Cannot start input worker: {e}"))
            .ok()?;
        Some(Self {
            watch,
            packets,
            status,
            overflow,
        })
    }

    pub fn watch(&self, keys: Keys) {
        let _ = self.watch.send(keys);
    }

    pub fn poll(&self, input: &mut MidiInput, profiles: &mut Profiles) -> bool {
        let mut topology_changed = false;
        for (key, number) in self.status.try_iter() {
            topology_changed = true;
            if let Some(number) = number {
                input.connected.insert(key, number);
            } else {
                input.disconnect(&key);
            }
        }
        if topology_changed {
            input.offer_slots(profiles);
        }
        let mut changed = false;
        for (source, channel, event, at) in self.packets.try_iter().take(512) {
            if input.connected.contains_key(&source) {
                changed |= input.message(profiles, source, channel, event, at);
            }
        }
        if self.overflow.swap(false, Ordering::AcqRel) {
            // A lost note-off must never leave a fret held indefinitely.
            input.clear();
        }
        changed
    }
}
