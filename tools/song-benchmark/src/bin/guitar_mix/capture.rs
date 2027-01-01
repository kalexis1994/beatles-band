use super::signal::{FRAMES_PER_MS, Frame};
use super::verification::Evidence;
use std::{
    fs,
    io::{self, BufRead, BufReader, Read, Seek, SeekFrom},
    path::Path,
};

const START_MS: usize = 3000;
const END_MS: usize = 19400;
const BYTES_PER_FRAME: usize = 8;

pub struct Capture {
    pub song: String,
    pub frames: Vec<Frame>,
    pub origin: usize,
    pub evidence: Evidence,
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

fn anchor(line: &str) -> Option<usize> {
    let (mix, note) = line
        .strip_prefix("[rhythm] mix_ms=")?
        .split_once(" note_ms=")?;
    let note: f64 = note.parse().ok()?;
    let start = mix.parse::<f64>().ok()? - note;
    ((0.0..=21000.).contains(&note) && (0.0..=600000.).contains(&start))
        .then_some((start * FRAMES_PER_MS as f64).round() as usize)
}

impl Capture {
    pub fn read(directory: &Path) -> io::Result<Self> {
        let mut song = None;
        let mut anchors = Vec::new();
        let mut evidence = Evidence::default();
        for line in BufReader::new(fs::File::open(directory.join("stderr.log"))?).lines() {
            let line = line?;
            evidence.observe(&line)?;
            if let Some(name) = line.strip_prefix("[pipeline-trace] song=") {
                if song.replace(name.to_owned()).is_some() {
                    return Err(invalid("Expected exactly one song per capture"));
                }
            } else if let Some(frame) = anchor(&line) {
                anchors.push(frame);
            }
        }
        let song = song.ok_or_else(|| invalid("Missing song identity"))?;
        evidence.validate()?;
        if anchors.len() < 16 {
            return Err(invalid("Missing mixer clock or guitar diagnostics"));
        }
        anchors.sort_unstable();
        let origin = anchors[anchors.len() / 2];
        if anchors
            .iter()
            .any(|frame| frame.abs_diff(origin) > 75 * FRAMES_PER_MS)
        {
            return Err(invalid("Unstable note-to-mixer timing"));
        }
        let mut mix = fs::File::open(directory.join("mix.f32"))?;
        mix.seek(SeekFrom::Start(
            ((origin + START_MS * FRAMES_PER_MS) * BYTES_PER_FRAME) as u64,
        ))?;
        let mut raw = vec![0; (END_MS - START_MS) * FRAMES_PER_MS * BYTES_PER_FRAME];
        mix.read_exact(&mut raw)?;
        let mut frames = Vec::with_capacity(raw.len() / BYTES_PER_FRAME);
        for &[a, b, c, d, e, f, g, h] in raw.as_chunks::<8>().0 {
            let pair = [
                f32::from_le_bytes([a, b, c, d]),
                f32::from_le_bytes([e, f, g, h]),
            ];
            if pair.iter().any(|x| !(-1.0..=1.0).contains(x)) {
                return Err(invalid("Invalid stereo f32le sample"));
            }
            frames.push(pair);
        }
        Ok(Self {
            song,
            frames,
            origin,
            evidence,
        })
    }

    pub fn frame_at(ms: usize) -> usize {
        (ms - START_MS) * FRAMES_PER_MS
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn uses_song_time_instead_of_process_start() {
        assert_eq!(anchor("[rhythm] mix_ms=2010.5 note_ms=10.5"), Some(96000));
        for bad in [
            "",
            "[rhythm] mix_ms=NaN note_ms=0",
            "[rhythm] mix_ms=0 note_ms=1",
        ] {
            assert_eq!(anchor(bad), None);
        }
    }
}
