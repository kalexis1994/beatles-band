//! Only the visual trial needs the optional green crash at the end of a fill.
//! Convert that marker through the tempo map, without retaining playable notes.
use midly::{MetaMessage, MidiMessage, TrackEventKind};

#[derive(Default)]
pub(super) struct Fills(Vec<f32>);

impl Fills {
    // The caller verifies a metrical timing of 480 ticks per quarter note.
    pub(super) fn read(bytes: &[u8]) -> Option<Self> {
        let (_, mut tracks) = midly::parse(bytes).ok()?;
        let mut tempos = vec![(0u32, 500_000u32)];
        let mut tick = 0u32;
        for event in tracks.next()?.ok()? {
            let event = event.ok()?;
            tick = tick.checked_add(event.delta.as_int())?;
            if let TrackEventKind::Meta(MetaMessage::Tempo(tempo)) = event.kind {
                if tempo.as_int() == 0 {
                    return None;
                }
                tempos.push((tick, tempo.as_int()));
            }
        }
        for track in tracks {
            let mut drums = false;
            let mut open = None;
            let mut ends = Vec::new();
            let mut tick = 0u32;
            let mut changes = tempos.iter().copied().peekable();
            let mut tempo = 500_000u32;
            let mut elapsed = 0u64;
            let mut previous = 0;
            for event in track.ok()? {
                let event = event.ok()?;
                tick = tick.checked_add(event.delta.as_int())?;
                match event.kind {
                    TrackEventKind::Meta(MetaMessage::TrackName(id)) => {
                        if id != b"PART DRUMS" {
                            break;
                        }
                        drums = true;
                    }
                    TrackEventKind::Midi { message, .. } if drums => {
                        let pressed = match message {
                            MidiMessage::NoteOn { key, vel } if key.as_int() == 124 => {
                                vel.as_int() != 0
                            }
                            MidiMessage::NoteOff { key, .. } if key.as_int() == 124 => false,
                            _ => continue,
                        };
                        if pressed {
                            if open.replace(tick).is_some() {
                                return None;
                            }
                            continue;
                        }
                        if open.take()? >= tick {
                            return None;
                        }
                        while let Some((start, speed)) =
                            changes.next_if(|(start, _)| *start <= tick)
                        {
                            elapsed += u64::from(start - previous) * u64::from(tempo);
                            tempo = speed;
                            previous = start;
                        }
                        let end = elapsed + u64::from(tick - previous) * u64::from(tempo);
                        ends.push((end as f64 / 480_000_000.) as f32);
                    }
                    _ => {}
                }
            }
            if drums && open.is_none() {
                return Some(Self(ends));
            }
        }
        None
    }

    pub(super) fn due(&self, now: f32) -> Option<usize> {
        let index = self.0.partition_point(|end| *end < now - 0.045);
        self.0
            .get(index)
            .filter(|end| **end <= now + 0.032)
            .map(|_| index)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fill_end_respects_tempo_changes_and_note_on_release() {
        let mut file = b"MThd\0\0\0\x06\0\x01\0\x02\x01\xe0".to_vec();
        // 480 ticks at 500 ms per beat, then 480 ticks at 250 ms.
        let conductor = &b"\x83\x60\xff\x51\x03\x03\xd0\x90\x00\xff\x2f\x00"[..];
        let drums =
            &b"\x00\xff\x03\x0aPART DRUMS\x00\x90\x7c\x7f\x87\x40\x90\x7c\x00\x00\xff\x2f\x00"[..];
        for track in [conductor, drums] {
            file.extend_from_slice(b"MTrk");
            file.extend_from_slice(&(track.len() as u32).to_be_bytes());
            file.extend_from_slice(track);
        }
        let fills = Fills::read(&file).unwrap();
        assert_eq!(fills.due(0.71), None);
        assert_eq!(fills.due(0.75), Some(0));
        assert_eq!(fills.due(0.8), None);
        assert!(Fills::read(&file[..20]).is_none());
    }
}
