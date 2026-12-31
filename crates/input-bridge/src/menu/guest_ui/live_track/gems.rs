//! Read the head and the tail independently. Native hits remove the head
//! widget before the tail finishes, even when both belong to the same gem.
use super::{Memory, Ornament, hits, scalar, word};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Phase {
    Approaching,
    Holding,
    Released,
    Missed,
}

pub(super) struct Gem {
    pub time: f32,
    pub end: f32,
    pub mask: u16,
    pub phase: Phase,
    pub ornament: Ornament,
}

/// GemManager owns a half-open active range over 64-byte Gem records.
/// The mask is a big-endian halfword, independent of the mesh transform.
pub(super) fn active_gems(
    memory: &Memory<'_>,
    manager: u32,
    hits: &mut hits::History,
    song_seconds: f32,
    ornament: impl Fn(u32) -> Ornament,
    mut emit: impl FnMut(Gem) -> Option<()>,
) -> Option<()> {
    if !song_seconds.is_finite() {
        return None;
    }
    let header = memory.read::<0x38>(manager)?;
    let begin = word(&header, 8)?;
    let end = word(&header, 12)?;
    let bytes = end.checked_sub(begin)?;
    let first = word(&header, 0x30)?;
    let last = word(&header, 0x34)?;
    if !bytes.is_multiple_of(64)
        || end > word(&header, 16)?
        || last > bytes / 64
        || last.checked_sub(first)? > hits::WINDOW_SIZE
    {
        return None;
    }
    let read_record = |index: u32| {
        let gem = memory.read::<64>(begin.checked_add(index.checked_mul(64)?)?)?;
        (word(&gem, 0)? == manager).then_some(gem)
    };
    let previous = hits.advance(begin, first, song_seconds);
    // A short note can leave the active window on the same tick as its hit.
    for index in previous.retired(first.min(bytes / 64)) {
        if let Some(gem) = read_record(index) {
            hits.observe(&previous, index, &gem);
        }
    }
    for index in first..last {
        let gem = read_record(index)?;
        let mask = hits.observe(&previous, index, &gem);
        let visible = word(&gem, 0x18)? != 0;
        let phase = match (gem[0x2c], gem[0x2d], gem[0x2e]) {
            (0, 0, _) if visible => Phase::Approaching,
            (0, 1, _) if visible => Phase::Missed,
            (1, 0, 0) => Phase::Holding,
            (1, 0, 1) => Phase::Released,
            _ => continue,
        };
        let time = scalar(&gem, 0x20)?;
        let end = scalar(&gem, 0x24)?;
        if matches!(phase, Phase::Holding | Phase::Released) && (end <= time || end <= song_seconds)
        {
            continue;
        }
        if !(1..=31).contains(&mask) {
            return None;
        }
        let decoration = match phase {
            Phase::Approaching | Phase::Missed => {
                let reference = word(&gem, 0x10)?;
                let drawable = u32::from_be_bytes(memory.read(reference.checked_add(0x10)?)?);
                ornament(drawable)
            }
            Phase::Holding | Phase::Released => Ornament {
                star: previous.is_phrase(index),
                hopo: false,
            },
        };
        if decoration.star {
            hits.remember_phrase(index);
        }
        emit(Gem {
            time,
            end,
            mask,
            phase,
            ornament: decoration,
        })?;
    }
    Some(())
}
