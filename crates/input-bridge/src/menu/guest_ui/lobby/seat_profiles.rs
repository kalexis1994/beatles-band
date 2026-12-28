//! BLES00532 caches the eligible local users in each MatchmakingSlot.
//! A virtual peripheral change does not generate a hardware reconnect.
use super::{Family, Memory, PAD_TABLE, PAD_TABLE_BYTES, slot_panels, word};
use crate::local_lobby::SeatProfiles;
use crate::menu::{dispatch::Guest, guest_ui::active_screen};

const UPDATE_ALL: u32 = 0x000e_76d0;
const PAD_STRIDE: usize = 0x68;
const HARDWARE_TYPE: usize = 0x5c;

fn observed_profiles(memory: &Memory<'_>) -> Option<SeatProfiles> {
    let pads = memory.read::<PAD_TABLE_BYTES>(PAD_TABLE)?;
    let mut profiles = SeatProfiles::default();
    for (port, profile) in profiles.iter_mut().enumerate() {
        // Read the game's decoded hardware type, not the peripheral class
        // we just reported. They can differ during the current input poll.
        *profile = match word(&pads, port * PAD_STRIDE + HARDWARE_TYPE)? {
            3 => Some(Family::Vocals),
            12 => Some(Family::Strings),
            14 => Some(Family::Drums),
            _ => None,
        };
    }
    Some(profiles)
}

pub(in crate::menu) fn refresh_seat_offers(
    memory: &Memory<'_>,
    guest: &impl Guest,
    previous: Option<SeatProfiles>,
) -> Option<SeatProfiles> {
    let profiles = observed_profiles(memory)?;
    if previous.is_some_and(|old| old != profiles) {
        let (_, screen, header) = active_screen(memory)?;
        if !memory
            .read::<20>(word(&header, 0x18)?)?
            .starts_with(b"matchmaking_screen\0")
        {
            return None;
        }
        slot_panels(memory, screen)?;
        // MatchmakingScreen::Handle("update_all") calls this method.
        // Leave the session and seat IDs entirely under game ownership.
        guest.call(UPDATE_ALL, [screen.into(), 0, 0, 0])?;
        if crate::local_lobby::trace_enabled() {
            eprintln!("[lobby] refreshed native seat offers for {profiles:?}");
        }
    }
    Some(profiles)
}
