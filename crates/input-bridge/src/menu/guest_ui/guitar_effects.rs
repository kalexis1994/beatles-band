//! Windows diagnostic build only. Read the local GemPlayer on the PPU
//! thread. Supply energy once, never write the deploy flag or FX selection.
use super::{Memory, lobby, stage::Property, word};
use crate::{gamepads::trial, menu::dispatch::Guest};
use std::cell::RefCell;

mod banks;
#[cfg(test)]
mod tests;
pub(in crate::menu) use banks::ARCHIVE;
mod track_audio;

const ENERGY_OFFSET: u32 = 0x108;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Processor {
    preset: i32,
    gains: bool,
    reverb: bool,
    has_directory: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct State {
    active: bool,
    selector: i32,
    processor: Option<Processor>,
}

struct Sample {
    player: u32,
    energy: f32,
    state: State,
}

impl Sample {
    fn read(memory: &Memory<'_>, user: u32) -> Option<Self> {
        let player = u32::from_be_bytes(memory.read(user.checked_add(0x12c)?)?);
        let bytes = memory.read::<0x1f8>(player)?;
        if word(&bytes, 0)? != 0xab5954
            || word(&bytes, 0xc0)? != user.checked_add(4)?
            || bytes[0x10c] > 1
        {
            return None;
        }
        let energy = f32::from_bits(word(&bytes, ENERGY_OFFSET as usize)?);
        if !(0.0..=1.0).contains(&energy) {
            return None;
        }
        // GemPlayer::Poll passes the selector to the processor at 0x99d9c.
        // An absent processor is a valid mode, distinct from an unreadable one.
        let processor = match word(&bytes, 0x1f0)? {
            0 => None,
            ptr => {
                let bus = memory.read::<0x68>(ptr)?;
                if bus[0x2c] > 1 || bus[0x2d] > 1 {
                    return None;
                }
                Some(Processor {
                    preset: word(&bus, 0x28)? as i32,
                    gains: bus[0x2c] != 0,
                    reverb: bus[0x2d] != 0,
                    // GetFxSend (0x9a230) needs this directory to find stage zero.
                    has_directory: word(&bus, 0x40)? != 0,
                })
            }
        };
        Some(Self {
            player,
            energy,
            state: State {
                active: bytes[0x10c] != 0,
                selector: word(&bytes, 0x1f4)? as i32,
                processor,
            },
        })
    }
}

#[derive(Default)]
struct Session {
    player: u32,
    primed: bool,
    last_ms: u32,
    previous: Option<State>,
    audio: track_audio::Fixture,
}

pub(in crate::menu) fn observe(
    guest: &impl Guest,
    memory: &Memory<'_>,
    playing: bool,
    write: &impl Fn(Property) -> bool,
) {
    thread_local! {static STATE:RefCell<Session>=RefCell::new(Session::default());}
    let Some(test) = trial::effects::selected() else {
        return;
    };
    if test.measures_mix() {
        banks::report_catalog_once(memory);
    }
    if !playing {
        STATE.with_borrow_mut(|session| *session = Session::default());
        return;
    }
    let Some(ms @ 0..=35_000) = trial::running_time_ms() else {
        return;
    };
    let Some(sample) = lobby::string_tracks(memory)
        .and_then(|tracks| tracks[1])
        .and_then(|(user, _)| Sample::read(memory, user))
    else {
        return;
    };
    let changed = STATE.with_borrow_mut(|session| session.observe(&sample, ms, write));
    if test.measures_mix() {
        let mut fixture = STATE.with_borrow_mut(|session| std::mem::take(&mut session.audio));
        fixture.poll(guest, memory, sample.player, ms);
        STATE.with_borrow_mut(|session| session.audio = fixture);
    }
    if changed {
        if test.measures_mix() {
            banks::report_player(memory, sample.player);
        }
        let flag = match super::guitar_processor::disabled(guest) {
            Some(true) => "true",
            Some(false) => "false",
            None => "unknown",
        };
        crate::benchmark::report(format!("guitar-mode disable_guitar_fx={flag}"));
    }
}

impl Session {
    fn observe(&mut self, sample: &Sample, ms: u32, write: &impl Fn(Property) -> bool) -> bool {
        let changed = self.player != sample.player;
        if changed {
            *self = Self {
                player: sample.player,
                ..Self::default()
            };
        }
        if !self.primed
            && (9000..10000).contains(&ms)
            && !sample.state.active
            && sample.energy < 0.5
            && let Some(address) = sample.player.checked_add(ENERGY_OFFSET)
        {
            self.primed = true;
            let applied = write(Property::new(address, &0.65f32.to_be_bytes()));
            crate::benchmark::report(format!("energy-fixture ms={ms} applied={applied}"));
        }
        if self.previous != Some(sample.state) || ms.saturating_sub(self.last_ms) >= 1000 {
            let State {
                active,
                selector,
                processor,
            } = sample.state;
            crate::benchmark::report(format!(
                "guitar-fx ms={ms} energy={:.4} active={active} switch={selector} processor={processor:?}",
                sample.energy
            ));
            self.previous = Some(sample.state);
            self.last_ms = ms;
        }
        changed
    }
}
