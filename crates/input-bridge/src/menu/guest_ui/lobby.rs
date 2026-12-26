//! BLES00532 MatchmakingScreen. Resolve each occupied seat by its full
//! session ID. Neither the slot order nor the local user list is port order.
use super::{Memory, PAD_TABLE, PAD_TABLE_BYTES, USER_MANAGER, word};
use crate::local_lobby::{Family, Member, Observation, PORT_COUNT, Seats};
use band_lobby::PerformanceRole;

const MATCHMAKING_SCREEN: u32 = 0x00ab_8800;
const MATCHMAKING_SLOT: u32 = 0x00ab_8998;
const LOCAL_USERS: usize = 7;
const USER_ID: usize = 0x134 + 0x2c;
const LOCAL_USER_BASE: u32 = 0x174;
type UserRecord = (u32, [u8; USER_ID + 16]);

#[cfg(test)]
mod tests;

pub(super) fn observe(memory: &Memory<'_>, screen: u32, current: &[u8; 52]) -> Observation {
    if word(current, 0) != Some(MATCHMAKING_SCREEN) {
        return Observation::Outside;
    }
    read_seats(memory, screen)
        .map(Observation::Lobby)
        .unwrap_or_default()
}

fn pointers<const N: usize>(memory: &Memory<'_>, object: &[u8], offset: usize) -> Option<[u8; N]> {
    let begin = word(object, offset)?;
    if !begin.is_multiple_of(4) || word(object, offset + 4)?.checked_sub(begin)? != N as u32 {
        return None;
    }
    memory.read(begin)
}

fn read_seats(memory: &Memory<'_>, screen: u32) -> Option<Seats> {
    let session = u32::from_be_bytes(memory.read(super::SESSION_MANAGER)?);
    let state = word(&memory.read::<0x9c>(session)?, 0x98)?;
    // MatchmakingScreen's session_busy handler calls 0x1ed08.
    if matches!(state, 1 | 2 | 4..=8) {
        return None;
    }
    let header = memory.read::<0x54>(screen)?;
    if word(&header, 0)? != MATCHMAKING_SCREEN {
        return None;
    }
    let slots = pointers::<16>(memory, &header, 0x4c)?;
    let manager = memory.read::<0x8c>(u32::from_be_bytes(memory.read(USER_MANAGER)?))?;
    if word(&manager, 0)? != 0xab3930 {
        return None;
    }
    let addresses = pointers::<{ LOCAL_USERS * 4 }>(memory, &manager, 0x34)?;
    let mut users = [(0, [0; USER_ID + 16]); LOCAL_USERS];
    for (index, record) in users.iter_mut().enumerate() {
        let address = word(&addresses, index * 4)?;
        *record = (address, memory.read(address)?);
    }
    let pads = memory.read::<PAD_TABLE_BYTES>(PAD_TABLE)?;
    let mut seats: Seats = [None; 4];
    let mut seen = [false; 4];
    for offset in (0..slots.len()).step_by(4) {
        let slot = memory.read::<0x38>(word(&slots, offset)?)?;
        let index = word(&slot, 0x30)? as usize;
        if word(&slot, 0)? != MATCHMAKING_SLOT
            || word(&slot, 0x2c)? != screen
            || word(&slot, 0x34)? == 0
            || std::mem::replace(seen.get_mut(index)?, true)
        {
            return None;
        }
        let start = 0x4c + 16 * index;
        let id = manager.get(start..start + 16)?.try_into().ok()?;
        if id == [0; 16] {
            continue;
        }
        let member = resolve_user(&users, &pads, id)?;
        if seats
            .iter()
            .flatten()
            .any(|other| other.port == member.port || other.id == member.id)
        {
            return None;
        }
        seats[index] = Some(member);
    }
    Some(seats)
}

// Mirror the lookup at 0x5553c0. Each enabled pad points at the LocalUser
// base, distinct from the Hmx::Object and the native seat number.
fn assigned_port(pads: &[u8; PAD_TABLE_BYTES], address: u32) -> Option<usize> {
    let base = address.checked_add(LOCAL_USER_BASE)?;
    let mut matching = (0..8)
        .filter(|&port| pads[0x348 + port] == 0 && word(pads, 0x54 + port * 0x68) == Some(base));
    let port = matching.next()?;
    (port < PORT_COUNT && matching.next().is_none()).then_some(port)
}

fn resolve_user(
    users: &[UserRecord],
    pads: &[u8; PAD_TABLE_BYTES],
    id: [u8; 16],
) -> Option<Member> {
    let mut matching = users.iter().filter(|(_, user)| user[USER_ID..] == id);
    let (address, user) = matching.next()?;
    if matching.next().is_some() || !super::is_local_user(user, *address) {
        return None;
    }
    let port = assigned_port(pads, *address)?;
    if user[0x1c] > 1 {
        return None;
    }
    let family = match word(user, 0x10)? {
        0 => Family::Drums,
        1 => Family::Strings,
        2 => Family::Vocals,
        3 => Family::Unassigned,
        _ => return None,
    };
    let track = match word(user, 0x0c)? {
        0 => Some(PerformanceRole::Drums),
        1 => Some(PerformanceRole::Bass),
        2 => Some(PerformanceRole::Guitar),
        3 => Some(PerformanceRole::Vocals),
        4 => None,
        _ => return None,
    };
    Some(Member {
        id,
        port,
        family,
        track,
        ready_to_load: user[0x1c] == 1,
    })
}
