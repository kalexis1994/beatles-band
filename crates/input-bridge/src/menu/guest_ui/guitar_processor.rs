//! Quickplay creates its FX bus in the GemPlayer constructor. The mode
//! must already allow effects when leaving difficulty selection.
use super::{Memory, lobby, stage::Property, word};
use crate::{
    local_lobby::PORT_COUNT,
    menu::{dispatch::Guest, guest_message},
    performance::Stage,
};
use std::cell::RefCell;

#[cfg(test)]
mod tests;

pub(in crate::menu) const GAME_MODE: u32 = 0x00bb_f040;
const DISABLE_GUITAR_FX: u32 = 0x00a3_3b40;
const GET_PROPERTY: u32 = 0x0059_dfd8;
const NODE_INT: u32 = 0x0058_7870;
const SET_GUITAR_FX: u32 = 0x0008_de58;
const BYPASS: u8 = 4;

// The constructor at 0x941e8 queries the Hmx::Object subobject. Only
// accept an inline boolean integer. Never overwrite a script or reference.
#[derive(Clone, Copy, PartialEq, Eq)]
struct ModeFlag {
    mode: u32,
    node: u32,
}

impl ModeFlag {
    fn resolve(guest: &impl Guest) -> Option<(Self, bool)> {
        let mode = guest.word(GAME_MODE)?;
        let object = mode.checked_add(0x1c)?;
        if guest.word(mode)? != 0xab3c04 || guest.word(object)? != 0xab3c6c {
            return None;
        }
        let symbol = guest_message::symbol(guest, DISABLE_GUITAR_FX)?;
        let node = guest.call(GET_PROPERTY, [object.into(), symbol.into(), 0, 0])?;
        if !(0x1000_0000..=0x1fff_fff8).contains(&node)
            || !node.is_multiple_of(4)
            || guest.word(node + 4)? != 0
        {
            return None;
        }
        let value = guest.word(node)?;
        if value > 1 || guest.call(NODE_INT, [node.into(), 0, 0, 0])? != value {
            return None;
        }
        Some((Self { mode, node }, value != 0))
    }

    fn set_disabled(self, disabled: bool, write: &impl Fn(Property) -> bool) -> bool {
        write(Property::new(self.node, &u32::from(disabled).to_be_bytes()))
    }
}

#[cfg(any(test, all(windows, feature = "song-benchmark")))]
pub(super) fn disabled(guest: &impl Guest) -> Option<bool> {
    Some(ModeFlag::resolve(guest)?.1)
}

#[derive(Default)]
struct Session {
    attempted: bool,
    owned: Option<ModeFlag>,
    last: [Option<u8>; PORT_COUNT],
}

impl Session {
    fn prepare(&mut self, guest: &impl Guest, write: &impl Fn(Property) -> bool) {
        self.last = [None; PORT_COUNT];
        if self.attempted {
            return;
        }
        self.attempted = true;
        match ModeFlag::resolve(guest) {
            Some((flag, true)) if flag.set_disabled(false, write) => self.owned = Some(flag),
            Some((_, false)) => (),
            _ => eprintln!("[guitar] Cannot enable the native Quickplay processor"),
        }
    }

    fn leave(&mut self, guest: &impl Guest, write: &impl Fn(Property) -> bool) {
        self.attempted = false;
        self.last = [None; PORT_COUNT];
        let Some(saved) = self.owned else { return };
        // A mode change may replace the entire property table. Resolve
        // it again and never write through a cached guest pointer.
        match ModeFlag::resolve(guest) {
            Some((current, false)) if current == saved => {
                if current.set_disabled(true, write) {
                    self.owned = None;
                }
            }
            Some(_) => self.owned = None,
            None => {
                self.owned = None;
                eprintln!(
                    "[guitar] Cannot verify the previous Quickplay mode, leaving it untouched"
                );
            }
        }
    }

    fn route(
        &mut self,
        guest: &impl Guest,
        memory: &Memory<'_>,
        pickups: [Option<u8>; PORT_COUNT],
    ) {
        if self.last == pickups {
            return;
        }
        let Some(tracks) = lobby::string_tracks(memory) else {
            return;
        };
        for (port, target) in pickups.into_iter().enumerate() {
            if self.last[port] == target {
                continue;
            }
            let Some((user, _)) = tracks[port] else {
                continue;
            };
            if select(guest, memory, user, target.unwrap_or(BYPASS)).is_some() {
                self.last[port] = target;
            }
        }
    }
}

fn select(guest: &impl Guest, memory: &Memory<'_>, user: u32, target: u8) -> Option<()> {
    if target > BYPASS {
        return None;
    }
    let player = u32::from_be_bytes(memory.read(user.checked_add(0x12c)?)?);
    let bytes = memory.read::<0x1f8>(player)?;
    if word(&bytes, 0)? != 0xab5954 || word(&bytes, 0xc0)? != user.checked_add(4)? {
        return None;
    }
    let bus = word(&bytes, 0x1f0)?;
    if bus == 0
        || memory.read::<0x68>(bus)?[0x2c..=0x2d]
            .iter()
            .any(|&flag| flag > 1)
    {
        return None;
    }
    let current = word(&bytes, 0x1f4)?;
    if current > u32::from(BYPASS) {
        return None;
    }
    if current != u32::from(target) {
        guest.call(SET_GUITAR_FX, [player.into(), target.into(), 0, 0])?;
    }
    Some(())
}

pub(in crate::menu) fn update(
    guest: &impl Guest,
    memory: &Memory<'_>,
    stage: Stage,
    enabled: bool,
    pickups: [Option<u8>; PORT_COUNT],
    write: &impl Fn(Property) -> bool,
) {
    thread_local! {static SESSION:RefCell<Session>=RefCell::new(Session::default());}
    SESSION.with(|cell| {
        let Ok(mut session) = cell.try_borrow_mut() else {
            return;
        };
        match stage {
            Stage::Idle if session.attempted || session.owned.is_some() => {
                session.leave(guest, write)
            }
            Stage::Selected(_) if enabled => session.prepare(guest, write),
            Stage::Playing(_) if enabled && session.attempted => {
                session.route(guest, memory, pickups)
            }
            _ => (),
        }
    });
}
