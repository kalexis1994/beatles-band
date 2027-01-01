//! BLES00532 MatchmakingScreen. Resolve each occupied seat by its full
//! session ID. Neither the slot order nor the local user list is port order.
use super::{Memory, PAD_TABLE, PAD_TABLE_BYTES, USER_MANAGER, word};
use crate::local_lobby::{Family, Member, Observation, PORT_COUNT, PartMenu, Seats};
use band_lobby::PerformanceRole;

pub(super) const MATCHMAKING_SCREEN: u32 = 0x00ab_8800;
pub(super) const QUICKPLAY_DIFFICULTY: u32 = 0x00ab_9b78;
const MATCHMAKING_SLOT: u32 = 0x00ab_8998;
const LOCAL_USERS: usize = 7;
const USER_ID: usize = 0x134 + 0x2c;
const LOCAL_USER_BASE: u32 = 0x174;
type UserRecord = (u32, [u8; USER_ID + 16]);

mod seat_profiles;
#[cfg(test)]
mod tests;
pub(in crate::menu) use seat_profiles::refresh_seat_offers;

pub(super) fn observe(memory: &Memory<'_>, screen: u32, current: &[u8; 52]) -> Observation {
    let name = word(current, 0x18).and_then(|address| memory.read::<20>(address));
    match (word(current, 0), name) {
        (Some(0xac3998), Some(n)) if n.starts_with(b"intro_movie_screen\0") => Observation::Intro,
        (Some(0xac3998), Some(n)) if n.starts_with(b"splash_screen\0") => {
            super::locale::language(memory)
                .map(Observation::Title)
                .unwrap_or_default()
        }
        (Some(0xac3440), Some(n)) if n.starts_with(b"main_screen_3\0") => Observation::LocalMenu,
        (Some(0xac3440), _) => Observation::MainMenu,
        (Some(0xac3998), Some(n)) if n.starts_with(b"song_select_screen\0") => Observation::Songs,
        (Some(QUICKPLAY_DIFFICULTY), Some(n)) if n.starts_with(b"qp_seldiff_screen\0") => {
            difficulty(memory, screen).unwrap_or_default()
        }
        (Some(MATCHMAKING_SCREEN), Some(n)) if n.starts_with(b"matchmaking_screen\0") => {
            read_seats(memory, screen)
                .map(Observation::Lobby)
                .unwrap_or_default()
        }
        _ => Observation::Outside,
    }
}

fn pointers<const N: usize>(memory: &Memory<'_>, object: &[u8], offset: usize) -> Option<[u8; N]> {
    let begin = word(object, offset)?;
    if !begin.is_multiple_of(4) || word(object, offset + 4)?.checked_sub(begin)? != N as u32 {
        return None;
    }
    memory.read(begin)
}

fn read_seats(memory: &Memory<'_>, screen: u32) -> Option<Seats> {
    slot_panels(memory, screen)?;
    membership(memory)
}

pub(super) fn slot_panels(memory: &Memory<'_>, screen: u32) -> Option<[u32; 4]> {
    let header = memory.read::<0x54>(screen)?;
    if word(&header, 0)? != MATCHMAKING_SCREEN {
        return None;
    }
    let slots = pointers::<16>(memory, &header, 0x4c)?;
    let mut panels = [0; 4];
    for offset in (0..slots.len()).step_by(4) {
        let slot = memory.read::<0x38>(word(&slots, offset)?)?;
        let index = word(&slot, 0x30)? as usize;
        if word(&slot, 0)? != MATCHMAKING_SLOT
            || word(&slot, 0x2c)? != screen
            || word(&slot, 0x34)? == 0
            || std::mem::replace(panels.get_mut(index)?, word(&slot, 0x34)?) != 0
        {
            return None;
        }
    }
    Some(panels)
}

/// Match a string track to the physical device through its local BandUser.
pub(super) fn string_tracks(memory: &Memory<'_>) -> Option<[Option<(u32, u32)>; PORT_COUNT]> {
    instrument_tracks(memory, |family, part| family == 1 && matches!(part, 1 | 2))
}

pub(in crate::menu) fn instrument_tracks(
    memory: &Memory<'_>,
    accepts: impl Fn(u32, u32) -> bool,
) -> Option<[Option<(u32, u32)>; PORT_COUNT]> {
    let manager = memory.read::<0x8c>(u32::from_be_bytes(memory.read(USER_MANAGER)?))?;
    if word(&manager, 0)? != 0xab3930 {
        return None;
    }
    let users = pointers::<{ LOCAL_USERS * 4 }>(memory, &manager, 0x34)?;
    let pads = memory.read::<PAD_TABLE_BYTES>(PAD_TABLE)?;
    let mut tracks = [None; PORT_COUNT];
    for pointer in users.as_chunks::<4>().0 {
        let address = u32::from_be_bytes(*pointer);
        let Some(port) = assigned_port(&pads, address) else {
            continue;
        };
        let user = memory.read::<0x144>(address)?;
        if !super::is_local_user(&user, address) || !accepts(word(&user, 0x10)?, word(&user, 12)?) {
            continue;
        }
        let track = word(&user, 0x128)?;
        if track != 0 && tracks[port].replace((address, track)).is_some() {
            return None;
        }
    }
    Some(tracks)
}

fn membership(memory: &Memory<'_>) -> Option<Seats> {
    let session = u32::from_be_bytes(memory.read(super::SESSION_MANAGER)?);
    let state = word(&memory.read::<0x9c>(session)?, 0x98)?;
    // MatchmakingScreen's session_busy handler calls 0x1ed08.
    if matches!(state, 1 | 2 | 4..=8) {
        return None;
    }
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
    for index in 0..4 {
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

/// The directory vector is indexed by native seat, including empty seats.
pub(super) fn difficulty_panels(memory: &Memory<'_>, screen: u32) -> Option<[u32; 4]> {
    let header = memory.read::<0x48>(screen)?;
    if word(&header, 0)? != QUICKPLAY_DIFFICULTY
        || !memory
            .read::<20>(word(&header, 0x18)?)?
            .starts_with(b"qp_seldiff_screen\0")
    {
        return None;
    }
    let panels = pointers::<16>(memory, &header, 0x40)?;
    let mut directories = [0; 4];
    for index in 0..4 {
        let directory = word(&panels, index * 4)?;
        if directory == 0 || directories.contains(&directory) {
            return None;
        }
        directories[index] = directory;
    }
    Some(directories)
}

fn difficulty(memory: &Memory<'_>, screen: u32) -> Option<Observation> {
    let panels = difficulty_panels(memory, screen)?;
    let seats = membership(memory)?;
    let mut menus = [None; 4];
    for (index, seat) in seats.iter().enumerate() {
        if seat.is_some_and(|user| user.family == Family::Strings && user.track.is_none()) {
            menus[index] = part_menu(memory, panels[index]);
        }
    }
    Some(Observation::Parts(seats, menus))
}

fn part_menu(memory: &Memory<'_>, directory: u32) -> Option<PartMenu> {
    let panel = memory.read::<0x1f8>(directory)?;
    if word(&panel, 0)? != super::PANEL_DIRECTORY {
        return None;
    }
    let focus = word(&panel, 0x1f4)?;
    let mut guitar = None;
    let mut bass = None;
    for (name, object) in memory.entries(&panel)? {
        let Some(key) = memory.read::<11>(name) else {
            continue;
        };
        let destination = if key.starts_with(b"bass.btn\0") {
            &mut bass
        } else if key.starts_with(b"guitar.btn\0") {
            &mut guitar
        } else {
            continue;
        };
        let component = object.checked_sub(0x1f8)?;
        let button = memory.read::<0x218>(component)?;
        if word(&button, 0)? != 0xac7300
            || word(&button, 0x214)? != directory
            || button[4] != 1
            || word(&button, 0x100)? != u32::from(component == focus)
        {
            return None;
        }
        *destination = Some(component);
    }
    let (guitar, bass) = (guitar?, bass?);
    (focus == guitar || focus == bass).then_some(PartMenu {
        directory,
        guitar,
        bass,
        focus,
    })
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
