//! Keep only the test player's track audible across missed notes. This is
//! MasterAudio::SetAutoOn, not player autoplay. It never hits a gem.
use super::{Guest, Memory, word};

const SET_AUTO_ON: u32 = 0x002b_4c28;
const END_MS: u32 = 20_000;

#[derive(Clone, Copy, PartialEq, Eq)]
struct Track {
    audio: u32,
    index: u32,
    entry: u32,
}

impl Track {
    fn read(memory: &Memory<'_>, player: u32) -> Option<(Self, bool)> {
        // Follow GemPlayer::PostLoad at 0x8dd10 through BeatMaster to
        // the audio track vector used by MasterAudio::MuteTrack.
        let player = memory.read::<0x1f8>(player)?;
        let index = word(&player, 0xe0)?;
        let master = memory.read::<0x1c>(word(&player, 0x1e8)?)?;
        let audio = word(&master, 0x18)?;
        let mixer = memory.read::<0x94>(audio)?;
        if word(&mixer, 0)? != 0xae2d10
            || word(&mixer, 4)? != 0xae2d94
            || word(&mixer, 8)? != 0xae2e04
            || word(&mixer, 0x38)? == 0
        {
            return None;
        }
        let start = word(&mixer, 0x88)?;
        let end = word(&mixer, 0x8c)?;
        let size = end.checked_sub(start)?;
        if start == 0
            || !start.is_multiple_of(4)
            || !size.is_multiple_of(4)
            || end > word(&mixer, 0x90)?
            || size > 64 * 4
            || index >= size / 4
        {
            return None;
        }
        let entry = u32::from_be_bytes(memory.read(start.checked_add(index * 4)?)?);
        if entry == 0 {
            return None;
        }
        let record = memory.read::<0x56>(entry)?;
        if record[0x4d] > 1 || record[0x55] > 1 {
            return None;
        }
        Some((
            Self {
                audio,
                index,
                entry,
            },
            record[0x55] == 1,
        ))
    }
}

#[derive(Default)]
pub(super) struct Fixture {
    saved: Option<(Track, bool)>,
    next_ms: u32,
    finished: bool,
}

impl Fixture {
    pub(super) fn poll(&mut self, guest: &impl Guest, memory: &Memory<'_>, player: u32, ms: u32) {
        if self.finished || ms < self.next_ms {
            return;
        }
        self.next_ms = ms.saturating_add(500);
        let Some((track, current)) = Track::read(memory, player) else {
            crate::benchmark::report(format!("mix-track ms={ms} unavailable"));
            return;
        };
        let (original, previous) = *self.saved.get_or_insert((track, current));
        if track != original {
            self.finished = true;
            crate::benchmark::report(format!("mix-track ms={ms} changed"));
            return;
        }
        let restore = ms >= END_MS;
        let desired = !restore || previous;
        if current != desired {
            guest.call(
                SET_AUTO_ON,
                [track.audio.into(), track.index.into(), desired.into(), 0],
            );
        }
        let verified = Track::read(memory, player) == Some((track, desired));
        crate::benchmark::report(format!(
            "mix-track ms={ms} index={} held={desired} verified={verified} previous={current}",
            track.index
        ));
        self.finished = restore && verified;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[derive(Default)]
    struct Mixer {
        held: Cell<bool>,
        writes: Cell<u8>,
        index: Cell<u32>,
        invalid: Cell<bool>,
    }
    impl Guest for Mixer {
        fn call(&self, entry: u32, args: [u64; 4]) -> Option<u32> {
            assert_eq!(entry, SET_AUTO_ON);
            assert_eq!([args[0], args[1], args[3]], [0x500, 1, 0]);
            self.held.set(args[2] == 1);
            self.writes.set(self.writes.get() + 1);
            Some(0)
        }
        fn word(&self, _: u32) -> Option<u32> {
            None
        }
        fn initialize(&self, _: u32, _: &[u8]) -> bool {
            false
        }
    }

    impl Mixer {
        fn read(&self, address: u32, bytes: &mut [u8]) -> bool {
            let mut set = |offset: usize, value: u32| {
                bytes[offset..offset + 4].copy_from_slice(&value.to_be_bytes())
            };
            match address {
                0x100 => {
                    set(0xe0, self.index.get());
                    set(0x1e8, 0x400);
                }
                0x400 => set(0x18, 0x500),
                0x500 => {
                    set(0, 0xae2d10);
                    set(4, 0xae2d94);
                    if !self.invalid.get() {
                        set(8, 0xae2e04);
                    }
                    set(0x38, 0x800);
                    set(0x88, 0x600);
                    set(0x8c, 0x608);
                    set(0x90, 0x608);
                }
                0x604 => set(0, 0x700),
                0x700 => bytes[0x55] = u8::from(self.held.get()),
                _ => return false,
            }
            true
        }
    }

    #[test]
    fn validates_the_track_and_restores_the_previous_override() {
        let mixer = Mixer::default();
        let read = |address, out: &mut [u8]| mixer.read(address, out);
        let memory = Memory(&read);
        mixer.index.set(2);
        assert!(Track::read(&memory, 0x100).is_none());
        mixer.index.set(1);
        mixer.invalid.set(true);
        assert!(Track::read(&memory, 0x100).is_none());
        mixer.invalid.set(false);
        for original in [false, true] {
            let mut fixture = Fixture::default();
            mixer.held.set(original);
            mixer.writes.set(0);
            for ms in [0, 1, 500, 18500] {
                fixture.poll(&mixer, &memory, 0x100, ms);
                assert!(mixer.held.get());
            }
            fixture.poll(&mixer, &memory, 0x100, END_MS);
            assert_eq!(mixer.held.get(), original);
            assert_eq!(mixer.writes.get(), if original { 0 } else { 2 });
        }
    }
}
