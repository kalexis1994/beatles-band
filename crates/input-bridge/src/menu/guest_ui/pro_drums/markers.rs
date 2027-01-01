//! PART DRUMS markers apply to every difficulty. Resolve intervals after
//! parsing so simultaneous notes and markers can occur in either order.
use midly::{MetaMessage, MidiMessage, Timing, TrackEventKind};
use std::ops::Range;

#[derive(Default)]
pub(super) struct Markers {
    toms: [Vec<Range<u32>>; 3],
    #[cfg(all(windows, feature = "song-benchmark"))]
    pub(super) fills: super::fill_timing::Fills,
}

impl Markers {
    pub fn tom(&self, lane: usize, tick: u32) -> bool {
        let intervals = &self.toms[lane];
        let next = intervals.partition_point(|range| range.end <= tick);
        intervals.get(next).is_some_and(|r| r.contains(&tick))
    }
    pub fn marked(&self) -> bool {
        self.toms.iter().any(|lane| !lane.is_empty())
    }

    pub fn parse(bytes: &[u8]) -> Option<(String, Self)> {
        let (header, tracks) = midly::parse(bytes).ok()?;
        if !matches!(header.timing,Timing::Metrical(division) if division.as_int()==480) {
            return None;
        }
        let mut name = None;
        let mut chart = None;
        for (index, track) in tracks.enumerate() {
            let mut tick = 0u32;
            let mut found = false;
            let mut ended = false;
            let mut open = [None; 3];
            let mut markers = Self::default();
            for event in track.ok()? {
                let event = event.ok()?;
                tick = tick.checked_add(event.delta.as_int())?;
                match event.kind {
                    TrackEventKind::Meta(MetaMessage::TrackName(id)) => {
                        if index == 0 {
                            if id.is_empty()
                                || id.len() >= 64
                                || !id.iter().all(|c| c.is_ascii_alphanumeric() || *c == b'_')
                            {
                                return None;
                            }
                            name = Some(std::str::from_utf8(id).ok()?.to_ascii_lowercase());
                            break;
                        }
                        if id != b"PART DRUMS" {
                            break;
                        }
                        if found || chart.is_some() {
                            return None;
                        }
                        found = true;
                    }
                    TrackEventKind::Meta(MetaMessage::EndOfTrack) => {
                        ended = true;
                        break;
                    }
                    TrackEventKind::Midi { message, .. } if found => {
                        let (key, pressed) = match message {
                            MidiMessage::NoteOn { key, vel } => (key.as_int(), vel.as_int() != 0),
                            MidiMessage::NoteOff { key, .. } => (key.as_int(), false),
                            _ => continue,
                        };
                        if !(110..=112).contains(&key) {
                            continue;
                        }
                        let lane = usize::from(key - 110);
                        if pressed {
                            if open[lane].replace(tick).is_some() {
                                return None;
                            }
                        } else {
                            let start = open[lane].take()?;
                            if start >= tick {
                                return None;
                            }
                            markers.toms[lane].push(start..tick);
                        }
                    }
                    _ => {}
                }
            }
            if found {
                if !ended || open.iter().any(Option::is_some) {
                    return None;
                }
                #[cfg(all(windows, feature = "song-benchmark"))]
                if super::beatlemania_trial::enabled() {
                    markers.fills = super::fill_timing::Fills::read(bytes).unwrap_or_default();
                }
                chart = Some(markers);
            }
        }
        Some((name?, chart?))
    }
}
