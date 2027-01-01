//! Aggregate the groups offered by the validated track before optional
//! deployment crashes are added. A fast hand run can span multiple pads.
use super::DrumSurface;

#[derive(Default)]
pub(super) struct Coverage {
    resolved: std::collections::HashSet<u32>,
    timing_ms: std::collections::HashMap<u32, i32>,
    misses: usize,
    groups: u32,
    chords: u32,
    triples: u32,
    previous_hand_ms: Option<u32>,
    run_length: u32,
    fast_runs: u32,
    longest_run: u32,
    paired: [Option<(DrumSurface, u32)>; 3],
    switches: u32,
    close_switches: u32,
    mismatches: u32,
}

impl Coverage {
    /// Keep the submission offset per native entry, including all members of
    /// a chord. Judgment can arrive several polls after the next strike.
    pub(super) fn submitted(&mut self, indices: &[u32], offset_ms: i32) {
        for index in indices {
            self.timing_ms.insert(*index, offset_ms);
        }
    }

    pub(super) fn timing(&self, index: u32) -> String {
        self.timing_ms.get(&index).map_or_else(
            || "submitted=false".to_owned(),
            |offset| format!("submitted=true offset_ms={offset}"),
        )
    }

    /// A resolved entry can remain in the native window for several polls.
    pub(super) fn new_miss(&mut self, index: u32, hit: bool) -> bool {
        if !self.resolved.insert(index) || hit {
            return false;
        }
        self.misses += 1;
        true
    }

    pub(super) fn group(&mut self, time_ms: u32, hits: &[Option<DrumSurface>; 5]) {
        self.groups += 1;
        let count = hits.iter().flatten().count();
        self.chords += u32::from(count >= 2);
        self.triples += u32::from(count >= 3);
        if hits[1..].iter().any(Option::is_some) {
            self.run_length = if self
                .previous_hand_ms
                .is_some_and(|last| time_ms.checked_sub(last).is_some_and(|gap| gap <= 125))
            {
                self.run_length + 1
            } else {
                1
            };
            self.previous_hand_ms = Some(time_ms);
            self.fast_runs += u32::from(self.run_length == 4);
            self.longest_run = self.longest_run.max(self.run_length);
        }
        for (last, hit) in self.paired.iter_mut().zip(&hits[2..]) {
            let Some(surface) = *hit else { continue };
            if let Some((prior, previous_ms)) = last.replace((surface, time_ms))
                && prior != surface
            {
                self.switches += 1;
                self.close_switches += u32::from(
                    time_ms
                        .checked_sub(previous_ms)
                        .is_some_and(|gap| gap <= 250),
                );
            }
        }
    }

    pub(super) fn delivery(&mut self, hits: &[Option<DrumSurface>; 5], buttons: u16) {
        let expected = hits
            .iter()
            .flatten()
            .fold(0, |mask, surface| mask | surface.button() as u16);
        self.mismatches += u32::from(buttons != expected);
    }

    pub(super) fn summary(&self) -> Option<String> {
        if self.groups == 0 {
            return None;
        }
        Some(format!(
            concat!(
                "drum-coverage groups={} chords={} triples={} fast_runs={} longest={}",
                " switches={} close_switches={} mismatched_polls={} observed_hits={} observed_misses={}"
            ),
            self.groups,
            self.chords,
            self.triples,
            self.fast_runs,
            self.longest_run,
            self.switches,
            self.close_switches,
            self.mismatches,
            self.resolved.len() - self.misses,
            self.misses,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use DrumSurface::*;

    #[test]
    fn roll_counts_hands_once_per_group_and_switches_only_within_a_lane() {
        let mut coverage = Coverage::default();
        let triple = [Some(Kick), Some(RedPad), Some(YellowTom), None, None];
        let pair = [None, None, Some(YellowCymbal), Some(BlueTom), None];
        let single = [None, Some(RedPad), None, None, None];
        coverage.group(0, &triple);
        coverage.group(125, &single);
        coverage.group(175, &[Some(Kick), None, None, None, None]);
        coverage.group(250, &pair);
        coverage.group(375, &single);
        coverage.group(500, &single);
        coverage.group(626, &triple);
        assert_eq!((coverage.fast_runs, coverage.longest_run), (1, 5));
        assert_eq!((coverage.chords, coverage.triples), (3, 2));
        assert_eq!((coverage.switches, coverage.close_switches), (2, 1));
        assert_eq!(coverage.run_length, 1);
    }

    #[test]
    fn missed_chord_members_keep_their_original_offset() {
        let mut coverage = Coverage::default();
        coverage.submitted(&[2, 3], -5);
        coverage.submitted(&[5], 23);
        assert_eq!(coverage.timing(2), "submitted=true offset_ms=-5");
        assert_eq!(coverage.timing(3), coverage.timing(2));
        assert_eq!(coverage.timing(4), "submitted=false");
        assert_eq!(coverage.timing(5), "submitted=true offset_ms=23");
    }

    #[test]
    fn repeated_polls_do_not_duplicate_judgments() {
        let mut coverage = Coverage::default();
        assert!(!coverage.new_miss(2, true));
        assert!(coverage.new_miss(3, false));
        assert!(!coverage.new_miss(3, false));
        assert_eq!(coverage.resolved.len(), 2);
        assert_eq!(coverage.misses, 1);
        coverage.delivery(&[Some(Kick), None, None, None, None], 0);
        assert_eq!(coverage.mismatches, 1);
    }
}
