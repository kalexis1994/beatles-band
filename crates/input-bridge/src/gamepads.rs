//! One input source owns both readings and identity for each physical port.
//! The SDK may poll from several threads. Never hold this lock during a guest call.
#[allow(unsafe_code)]
mod bridge;
#[allow(unsafe_code)]
mod sdl;

use crate::{controller_profiles::Family, local_lobby::PORT_COUNT};
use std::{
    sync::Mutex,
    time::{Duration, Instant},
};

const CAPACITY: usize = PORT_COUNT - 1;
static GAMEPADS: Mutex<Option<Gamepads>> = Mutex::new(None);

pub(super) fn identity(port: usize) -> Option<(u32, std::sync::Arc<str>, Family)> {
    let index = port.checked_sub(1)?;
    let pads = GAMEPADS.lock().ok()?;
    let pad = pads.as_ref()?.slots.get(index)?.as_ref()?;
    Some((pad.id, pad.identity.clone(), pad.family))
}

pub(super) fn family(port: usize) -> Option<Family> {
    let index = port.checked_sub(1)?;
    let pads = GAMEPADS.lock().ok()?;
    Some(pads.as_ref()?.slots.get(index)?.as_ref()?.family)
}

struct Gamepads {
    slots: [Option<sdl::Controller>; CAPACITY],
    sampled: Option<Instant>,
    scanned: Option<Instant>,
}

impl Gamepads {
    fn refresh(&mut self) {
        let now = Instant::now();
        // cellPad polls every slot for each guest query, including empty ports.
        if self
            .sampled
            .is_some_and(|last| now.duration_since(last) < Duration::from_millis(1))
        {
            return;
        }
        self.sampled = Some(now);
        sdl::update();
        if self
            .scanned
            .is_some_and(|last| now.duration_since(last) < Duration::from_millis(200))
        {
            return;
        }
        self.scanned = Some(now);
        let Some(ids) = sdl::connected_ids() else {
            return;
        };
        let previous = self
            .slots
            .each_ref()
            .map(|slot| slot.as_ref().map(|pad| pad.id));
        reconcile(&mut self.slots, &ids, |pad| pad.id, sdl::Controller::open);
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
fn reconcile<T>(
    slots: &mut [Option<T>],
    connected: &[u32],
    id: impl Fn(&T) -> u32,
    open: impl Fn(u32) -> Option<T>,
) {
    for slot in slots.iter_mut() {
        if slot
            .as_ref()
            .is_some_and(|pad| !connected.contains(&id(pad)))
        {
            *slot = None;
        }
    }
    for &candidate in connected {
        if slots.iter().flatten().any(|pad| id(pad) == candidate) {
            continue;
        }
        let Some(vacant) = slots.iter_mut().find(|slot| slot.is_none()) else {
            break;
        };
        *vacant = open(candidate);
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
            reconcile(&mut slots, ids, |id| *id, |id| (id != 0).then_some(id));
            assert_eq!(slots, expected);
        }
    }
}
