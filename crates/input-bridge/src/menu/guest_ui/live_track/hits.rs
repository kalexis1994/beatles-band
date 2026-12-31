//! Track native judgments independently for each bound GemManager.
//! A held fret, a missing drawable or a moving strike line cannot award a hit.
use super::LAYOUT;

const LIFETIME_SECONDS: f32 = 0.235;
pub(super) const WINDOW_SIZE: u32 = u128::BITS;

/// One bit per unjudged record in the validated active window.
#[derive(Default, Clone, Copy)]
pub(super) struct Pending {
    first: u32,
    bits: u128,
    phrases: u128,
}

impl Pending {
    fn contains(self, index: u32) -> bool {
        index
            .checked_sub(self.first)
            .is_some_and(|bit| bit < WINDOW_SIZE && self.bits & (1 << bit) != 0)
    }

    pub fn is_phrase(self, index: u32) -> bool {
        index
            .checked_sub(self.first)
            .is_some_and(|bit| bit < WINDOW_SIZE && self.phrases & (1 << bit) != 0)
    }

    pub fn retired(self, first: u32) -> impl Iterator<Item = u32> {
        (self.first..first.min(self.first + WINDOW_SIZE - self.bits.leading_zeros()))
            .filter(move |&index| self.contains(index))
    }
}

#[derive(Default, Clone, Copy)]
pub(super) struct History {
    table: u32,
    song_seconds: f32,
    pending: Pending,
    started: [Option<f32>; 3],
    pub phrase_hits: [bool; 3],
}

impl History {
    pub fn advance(&mut self, table: u32, first: u32, song_seconds: f32) -> Pending {
        // A new chart, a seek or a gap longer than the entire effect must
        // establish a fresh baseline without replaying old judgments.
        if self.table != table
            || !(0.0..LIFETIME_SECONDS).contains(&(song_seconds - self.song_seconds))
        {
            self.started = [None; 3];
            self.pending = Pending::default();
        }
        self.table = table;
        self.song_seconds = song_seconds;
        std::mem::replace(
            &mut self.pending,
            Pending {
                first,
                ..Pending::default()
            },
        )
    }

    // The next tick may already have lost the star widget. Remember the
    // current classification by chart index while it is still available.
    pub fn remember_phrase(&mut self, index: u32) {
        self.pending.phrases |= 1 << (index - self.pending.first);
    }

    pub fn observe(&mut self, previous: &Pending, index: u32, gem: &[u8; 64]) -> u16 {
        let mask = u16::from_be_bytes([gem[0x30], gem[0x31]]);
        // GemManager::Hit clears the widget before setting +0x2c.
        // +0x2d records a miss and +0x2e tracks release separately.
        match (gem[0x2c], gem[0x2d]) {
            (0, 0) if index >= self.pending.first => {
                self.pending.bits |= 1 << (index - self.pending.first);
            }
            (1, 0) if previous.contains(index) && (1..=31).contains(&mask) => {
                #[cfg(feature = "song-benchmark")]
                crate::benchmark::report(format!("live-hit {} {index} {mask}", self.song_seconds));
                for (slot, position) in LAYOUT.positions().iter().enumerate() {
                    if mask & (1 << slot) != 0 {
                        self.started[position.lane] = Some(self.song_seconds);
                        self.phrase_hits[position.lane] = previous.is_phrase(index);
                    }
                }
            }
            _ => {}
        }
        mask
    }

    pub fn progress(&self) -> [Option<f32>; 3] {
        self.started.map(|start| {
            let fraction = (self.song_seconds - start?) / LIFETIME_SECONDS;
            (0.0..1.0).contains(&fraction).then_some(fraction)
        })
    }
}
