//! Observe the mounted archive and the local player's loaded FX separately.
//! A catalog name alone cannot prove that a directory or a send was loaded.
use super::{Memory, word};
use crate::benchmark::report;
use std::cell::Cell;

// Archive initialization at 0x549e80 stores TheArchive in the OS globals.
pub(in crate::menu) const ARCHIVE: u32 = 0x00c3_5044;

#[derive(Debug, PartialEq)]
struct Catalog {
    guitar: bool,
    bass: bool,
    microphone: bool,
}

impl Catalog {
    fn read(memory: &Memory<'_>, archive: u32) -> Option<Self> {
        let header = memory.read::<0x3c>(archive)?;
        // ArkHash contains the start, capacity end and next free byte.
        let start = word(&header, 0x28)?;
        let limit = word(&header, 0x2c)?;
        let used = word(&header, 0x30)?;
        let len = used.checked_sub(start)?;
        if !(1..=512 * 1024).contains(&len)
            || used > limit
            || start < 0x1000_0000
            || limit > 0x2000_0000
        {
            return None;
        }
        let mut names = vec![0; len as usize];
        let mut address = start;
        for chunk in names.chunks_mut(4096) {
            if !(memory.0)(address, chunk) {
                return None;
            }
            address = address.checked_add(chunk.len() as u32)?;
        }
        if memory.read::<0x3c>(archive)? != header {
            return None;
        }
        Self::parse(&names)
    }

    fn parse(names: &[u8]) -> Option<Self> {
        let includes = |target: &[u8]| {
            names
                .split(|b| *b == 0)
                .any(|name| name.eq_ignore_ascii_case(target))
        };
        // Known banks distinguish a complete game catalog from a partial snapshot.
        if names.last() != Some(&0)
            || !includes(b"sfx/gen")
            || !includes(b"audio_mixer.milo_ps3")
            || !includes(b"ingame_bank.milo_ps3")
        {
            return None;
        }
        Some(Self {
            guitar: includes(b"guitar_fx.milo_ps3"),
            bass: includes(b"bass_fx.milo_ps3"),
            microphone: includes(b"mic_fx.milo_ps3"),
        })
    }
}

pub(super) fn report_catalog_once(memory: &Memory<'_>) {
    thread_local! {static REPORTED: Cell<bool> = const { Cell::new(false) };}
    if REPORTED.get() {
        return;
    }
    let Some(address) = memory
        .read(ARCHIVE)
        .map(u32::from_be_bytes)
        .filter(|p| *p != 0)
    else {
        return;
    };
    REPORTED.set(true);
    match Catalog::read(memory, address) {
        Some(Catalog {
            guitar,
            bass,
            microphone,
        }) => report(format!(
            "fx-catalog guitar={guitar} bass={bass} microphone={microphone}"
        )),
        None => report("fx-catalog unavailable".into()),
    }
}

pub(super) fn report_player(memory: &Memory<'_>, player: u32) {
    let Some(bus) = player
        .checked_add(0x1f0)
        .and_then(|addr| memory.read(addr))
        .map(u32::from_be_bytes)
        .and_then(|ptr| memory.read::<0x68>(ptr))
    else {
        return;
    };
    let (Some(track @ (1 | 2)), Some(config), Some(directory), Some(loader)) = (
        word(&bus, 0x30),
        word(&bus, 0x38),
        word(&bus, 0x40),
        word(&bus, 0x44),
    ) else {
        return;
    };
    let instrument = if track == 2 { "guitar" } else { "bass" };
    let triggers = memory
        .read::<16>(directory)
        .and_then(|header| memory.entries(&header))
        .map(|entries| {
            preset_mask(
                entries
                    .iter()
                    .filter_map(|&(name, _)| memory.read::<10>(name)),
            )
        });
    report(format!(
        "fx-bank instrument={instrument} config={} loading={} directory={} preset_mask={triggers:?}",
        config != 0,
        loader != 0,
        directory != 0
    ));
}

fn preset_mask(names: impl Iterator<Item = [u8; 10]>) -> u8 {
    names.fold(0, |mask, name| match &name {
        [
            b'f',
            b'x',
            b'_',
            id @ b'0'..=b'3',
            b'.',
            b't',
            b'r',
            b'i',
            b'g',
            0,
        ] => mask | (1 << (id - b'0')),
        _ => mask,
    })
}

#[cfg(test)]
mod tests;
