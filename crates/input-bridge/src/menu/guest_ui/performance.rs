//! BLES00532 local Quickplay. Read the same setlist entry as the native
//! "song" message. A transitional screen never replaces a settled selection.
use super::{Memory, PERFORMER_HOOK, lobby::QUICKPLAY_DIFFICULTY, word};
use crate::performance::{Song, Stage};

pub(super) fn observe(memory: &Memory<'_>, screen: &[u8; 52]) -> Option<Stage> {
    let name = memory.read::<20>(word(screen, 0x18)?)?;
    let phase = match (word(screen, 0)?, name.as_slice()) {
        (QUICKPLAY_DIFFICULTY, name) if name.starts_with(b"qp_seldiff_screen\0") => Stage::Selected,
        (0xac3998, name) if name.starts_with(b"game_screen\0") => Stage::Playing,
        (_, name) if name.starts_with(b"pause_screen\0") => return None,
        _ => return Some(Stage::Idle),
    };
    Some(current_song(memory).map_or(Stage::Idle, phase))
}

/// During transitions the normal UI snapshot deliberately hides the current
/// panel. Only promote an already validated selection on a forward transition.
pub(in crate::menu) fn leaving_difficulty(memory: &Memory<'_>, song: Song) -> Stage {
    let Some(ui) = memory.read::<124>(super::BAND_UI) else {
        return Stage::Idle;
    };
    if word(&ui, 0) == Some(super::BAND_UI_VTABLE)
        && word(&ui, 4) != Some(0)
        && word(&ui, 8) == Some(0)
        && current_song(memory) == Some(song)
    {
        Stage::Loading(song)
    } else {
        Stage::Idle
    }
}

fn current_song(memory: &Memory<'_>) -> Option<Song> {
    // 0x0fecb0 installs MetaPerformerHook and its QuickplayPerformer.
    let address = u32::from_be_bytes(memory.read(PERFORMER_HOOK)?);
    let hook = memory.read::<44>(address)?;
    if word(&hook, 0)? != 0xab92c8 {
        return None;
    }
    let performer = memory.read::<92>(word(&hook, 0x28)?)?;
    if word(&performer, 0)? != 0xab9324 {
        return None;
    }
    // 0x0fbe48 indexes the song vector by the number of completed songs.
    let songs = word(&performer, 0x44)?;
    let bytes = vector_bytes(&performer, 0x44)?;
    let completed = vector_bytes(&performer, 0x50)?;
    if completed >= bytes {
        return None;
    }
    let symbol = u32::from_be_bytes(memory.read(songs.checked_add(completed)?)?);
    Song::parse(memory.read(symbol)?)
}

fn vector_bytes(performer: &[u8], offset: usize) -> Option<u32> {
    let start = word(performer, offset)?;
    let end = word(performer, offset + 4)?;
    let capacity = word(performer, offset + 8)?;
    let size = end.checked_sub(start)?;
    (start != 0 && start.is_multiple_of(4) && size.is_multiple_of(4) && end <= capacity)
        .then_some(size)
}

#[cfg(test)]
mod tests;
