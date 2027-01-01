//! One input source owns both readings and identity for each physical port.
//! The SDK may poll from several threads. Never hold this lock during a guest call.
#[allow(unsafe_code)]
mod bridge;
mod emulation;
mod generic_guitar;
pub(crate) mod guitar_setup;
#[cfg(feature = "song-benchmark")]
pub(crate) use emulation::trial;
#[allow(unsafe_code)]
mod instrument_hid;
mod instrument_reader;
#[allow(unsafe_code)]
mod sdl;
#[cfg(any(test, feature = "song-benchmark"))]
mod usb_layout;
#[cfg(feature = "song-benchmark")]
mod usb_trial;
mod xinput_drums;

use crate::{controller_profiles::Family, local_lobby::PORT_COUNT};
use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

const CAPACITY: usize = PORT_COUNT - 1;

#[cfg(feature = "song-benchmark")]
pub(crate) fn virtual_usb(action: &str, down: bool) -> bool {
    let Ok(mut guard) = GAMEPADS.lock() else {
        return false;
    };
    let Some(pads) = guard.as_mut() else {
        return false;
    };
    match action {
        name if name.starts_with("connect") => {
            let Some(layout) = usb_layout::LAYOUTS
                .iter()
                .find(|layout| layout.command == name)
            else {
                return false;
            };
            if down && pads.test_guitar.is_none() {
                pads.test_guitar = usb_trial::Device::attach(*layout);
            }
            pads.test_guitar
                .as_ref()
                .is_some_and(|device| device.layout() == name)
        }
        "disconnect" => {
            pads.test_guitar = None;
            true
        }
        _ => pads
            .test_guitar
            .as_ref()
            .is_some_and(|guitar| guitar.send(action, down)),
    }
}

pub(crate) fn start_pressed() -> bool {
    (0..CAPACITY).any(|slot| bridge::band_read_gamepad(slot as u32).buttons & 0x0010 != 0)
}
static GAMEPADS: Mutex<Option<Gamepads>> = Mutex::new(None);

pub(super) struct Identity {
    pub id: u32,
    pub key: Arc<str>,
    pub family: Family,
    pub guitar: Option<input_prompts::guitar::Style>,
    pub drums: Option<[bool; 3]>,
}

pub(super) fn identity(port: usize) -> Option<Identity> {
    let index = port.checked_sub(1)?;
    let pads = GAMEPADS.lock().ok()?;
    let pad = pads.as_ref()?.slots.get(index)?.as_ref()?;
    Some(Identity {
        id: pad.id,
        key: pad.identity.clone(),
        family: pad.family,
        guitar: pad.guitar_style(),
        drums: pad.drum_lanes(),
    })
}

pub(super) struct FreshInput {
    pub family: Family,
    pub guitar: Option<crate::guitar::Snapshot>,
    pub drums: Option<(u16, [bool; 3])>,
}

/// Only called by the fresh CellPad path. Read the type and input together
/// so a concurrent device replacement cannot mix two controller snapshots.
pub(super) fn fresh_input(
    port: usize,
    targets: crate::drum_surface::Targets,
    playing: bool,
) -> Option<FreshInput> {
    let index = port.checked_sub(1)?;
    let mut pads = GAMEPADS.lock().ok()?;
    let pads = pads.as_mut()?;
    let pad = pads.slots.get_mut(index)?.as_mut()?;
    let snapshot = pad.poll_guitar();
    #[cfg(feature = "song-benchmark")]
    if let (Some(device), Some(input)) = (&mut pads.test_guitar, snapshot) {
        device.observe(pad.id, input);
    }
    Some(FreshInput {
        family: pad.family,
        guitar: snapshot,
        drums: pad.poll_drums(targets, playing),
    })
}

#[cfg(feature = "song-benchmark")]
pub(crate) fn menu_frets() -> [u8; 2] {
    emulation::menu_frets(
        identity(1).and_then(|pad| pad.guitar) == Some(input_prompts::guitar::Style::Live),
    )
}

pub(super) fn virtual_key(key: u16, down: bool) -> bool {
    let Ok(mut guard) = GAMEPADS.lock() else {
        return false;
    };
    guard.as_mut().is_some_and(|pads| {
        pads.virtual_receivers()
            .any(|receiver| receiver.key(key, down, Instant::now()))
    })
}

pub(super) fn clear_virtual_keys() -> usize {
    let Ok(mut guard) = GAMEPADS.lock() else {
        return 0;
    };
    let Some(pads) = guard.as_mut() else { return 0 };
    for receiver in pads.virtual_receivers() {
        receiver.clear();
    }
    pads.virtual_count
}

/// The driver polls a neutral carrier for a MIDI endpoint. Its buttons are
/// consumed only once per fresh CellPad read, after the player's role is known.
pub(crate) fn midi_key(port: usize) -> Option<Arc<str>> {
    let pads = GAMEPADS.lock().ok()?;
    pads.as_ref()?.midi.get(port.checked_sub(1)?)?.clone()
}

pub(crate) fn offer_midi(inputs: Vec<Arc<str>>) {
    if let Ok(mut guard) = GAMEPADS.lock()
        && let Some(pads) = guard.as_mut()
    {
        pads.offered = inputs;
        pads.scanned = None;
    }
}

#[derive(Default)]
struct Gamepads {
    virtual_count: usize,
    guitar_profiles: generic_guitar::Profiles,
    monitor: Option<sdl::joystick::Monitor>,
    #[cfg(feature = "song-benchmark")]
    test_guitar: Option<usb_trial::Device>,
    failed_receivers: Vec<u32>,
    offered: Vec<Arc<str>>,
    midi: [Option<Arc<str>>; CAPACITY],
    slots: [Option<sdl::Controller>; CAPACITY],
    sampled: Option<Instant>,
    scanned: Option<Instant>,
}

impl Gamepads {
    fn with_guitars(models: &[crate::guitar::Model]) -> Self {
        let mut pads = Self::default();
        for (index, &model) in models.iter().enumerate() {
            let Some(receiver) = emulation::Receiver::new(index, model) else {
                break;
            };
            pads.slots[index] = Some(sdl::Controller::emulated(index, receiver));
            pads.virtual_count += 1;
            eprintln!("[guitar] virtual port={} model={model:?}", index + 1);
        }
        pads
    }

    fn virtual_receivers(&mut self) -> impl Iterator<Item = &mut emulation::Receiver> {
        self.slots[..self.virtual_count]
            .iter_mut()
            .flatten()
            .filter_map(sdl::Controller::receiver_mut)
    }

    fn refresh(&mut self) {
        let now = Instant::now();
        // Multiple connected ports and the settings editor can poll in the
        // same millisecond. Empty ports are probed much less frequently.
        if self
            .sampled
            .is_some_and(|last| now.duration_since(last) < Duration::from_millis(1))
        {
            return;
        }
        self.sampled = Some(now);
        #[cfg(feature = "song-benchmark")]
        if let Some(device) = &mut self.test_guitar {
            device.drive();
        }
        sdl::update();
        if self
            .monitor
            .as_mut()
            .is_some_and(|monitor| !monitor.sample())
        {
            self.monitor = None;
        }
        // While remapping, the old layout must not publish the very same
        // gesture as a menu action or switch the footer to the test device.
        let learning = self.learning_instance();
        for controller in self.slots.iter_mut().flatten() {
            if Some(controller.id) == learning {
                controller.clear_guitar_input();
            } else {
                controller.sample_joystick(now);
            }
        }
        if self
            .scanned
            .is_some_and(|last| now.duration_since(last) < Duration::from_millis(200))
        {
            return;
        }
        self.scanned = Some(now);
        let Some(mut ids) = sdl::connected_ids(&self.guitar_profiles) else {
            return;
        };
        // A failed receiver must not reserve a port or repeatedly send setup
        // commands. SDL assigns a fresh instance ID on physical reconnection.
        self.failed_receivers.retain(|id| ids.contains(id));
        for slot in &mut self.slots {
            let Some(pad) = slot else { continue };
            if pad.receiver_failed() && ids.contains(&pad.id) {
                // XInput users can reconnect on the same SDL instance. Only
                // HID readers need quarantine to avoid repeating setup writes.
                if sdl::has_mapping(pad.id, &self.guitar_profiles) {
                    self.failed_receivers.push(pad.id);
                } else {
                    *slot = None;
                }
            }
        }
        ids.retain(|id| !self.failed_receivers.contains(id));
        let previous = self
            .slots
            .each_ref()
            .map(|slot| slot.as_ref().map(|pad| pad.id));
        for slot in &mut self.midi {
            if slot.as_ref().is_some_and(|key| !self.offered.contains(key)) {
                *slot = None;
            }
        }
        // Simulated receivers own the leading ports for this process. Their
        // IDs are never compared with SDL's physical instance IDs.
        reconcile(
            &mut self.slots[self.virtual_count..],
            &ids,
            &self.midi.each_ref().map(Option::is_some)[self.virtual_count..],
            |pad| pad.id,
            |id| {
                let controller = sdl::Controller::open(id, &self.guitar_profiles);
                if controller.is_none() && sdl::has_mapping(id, &self.guitar_profiles) {
                    self.failed_receivers.push(id);
                }
                controller
            },
        );
        let before = self.midi.clone();
        reconcile(
            &mut self.midi,
            &self.offered,
            self.slots.each_ref().map(Option::is_some),
            Arc::clone,
            Some,
        );
        for (index, slot) in self.midi.iter().enumerate() {
            if slot.is_some() && slot != &before[index] {
                eprintln!("[midi] Assigned independent controller port {}", index + 1);
            }
        }
        for (index, (before, current)) in previous.into_iter().zip(&self.slots).enumerate() {
            if let Some(pad) = current
                && before != Some(pad.id)
            {
                eprintln!(
                    "[gamepads] port={} id={} profile={:?}",
                    index + 1,
                    pad.id,
                    pad.family
                );
            }
        }
    }
}

/// Keep survivors in place even if enumeration changes order or leaves holes.
fn reconcile<T, K: Clone + PartialEq>(
    slots: &mut [Option<T>],
    connected: &[K],
    reserved: impl AsRef<[bool]>,
    id: impl Fn(&T) -> K,
    mut open: impl FnMut(K) -> Option<T>,
) {
    let reserved = reserved.as_ref();
    for slot in slots.iter_mut() {
        if slot
            .as_ref()
            .is_some_and(|pad| !connected.contains(&id(pad)))
        {
            *slot = None;
        }
    }
    for candidate in connected {
        if slots.iter().flatten().any(|pad| &id(pad) == candidate) {
            continue;
        }
        let Some((_, vacant)) = slots
            .iter_mut()
            .enumerate()
            .find(|(i, slot)| !reserved[*i] && slot.is_none())
        else {
            break;
        };
        *vacant = open(candidate.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removal_reordering_and_a_failed_open_never_move_the_other_player() {
        let mut slots = [None; CAPACITY];
        for (ids, expected) in [
            (&[7, 8, 9, 10][..], [Some(7), Some(8), Some(9)]),
            (&[9, 8, 7][..], [Some(7), Some(8), Some(9)]),
            (&[9, 8, 8, 0][..], [None, Some(8), Some(9)]),
            (&[8, 11, 9][..], [Some(11), Some(8), Some(9)]),
            (&[][..], [None; CAPACITY]),
        ] {
            reconcile(
                &mut slots,
                ids,
                [false; CAPACITY],
                |id| *id,
                |id| (id != 0).then_some(id),
            );
            assert_eq!(slots, expected);
        }
    }

    #[test]
    fn midi_and_gamepads_share_capacity_without_moving_existing_players() {
        let mut midi = [None; CAPACITY];
        let mut pads = [Some(5), None, None];
        reconcile(
            &mut midi,
            &[3, 4, 6],
            pads.each_ref().map(Option::is_some),
            |k| *k,
            Some,
        );
        assert_eq!(midi, [None, Some(3), Some(4)]);
        reconcile(
            &mut pads,
            &[5, 8],
            midi.each_ref().map(Option::is_some),
            |k| *k,
            Some,
        );
        assert_eq!(pads, [Some(5), None, None]);
        reconcile(
            &mut midi,
            &[4],
            pads.each_ref().map(Option::is_some),
            |k| *k,
            Some,
        );
        reconcile(
            &mut pads,
            &[8, 5],
            midi.each_ref().map(Option::is_some),
            |k| *k,
            Some,
        );
        assert_eq!(midi, [None, None, Some(4)]);
        assert_eq!(pads, [Some(5), Some(8), None]);
    }
}
