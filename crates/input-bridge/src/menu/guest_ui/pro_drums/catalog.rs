//! The two supported PS3 editions store the catalog MIDIs in ARK part 6.
//! Open once on a worker when a mapped kit is present. Keep only markers.
use super::markers::Markers;
use std::{
    collections::HashMap,
    fs::File,
    io::{self, Read, Seek, SeekFrom},
    path::PathBuf,
    sync::mpsc,
};

type Index = HashMap<String, Markers>;

#[derive(Default)]
pub(super) enum Catalog {
    #[default]
    Idle,
    Reading(mpsc::Receiver<io::Result<Index>>),
    Ready(Index),
    Unavailable,
}

impl Catalog {
    pub fn poll(&mut self) {
        match self {
            Self::Idle => {
                let (tx, rx) = mpsc::sync_channel(1);
                *self = match std::thread::Builder::new()
                    .name("Drum markers".into())
                    .spawn(move || {
                        let _ = tx.send(load());
                    }) {
                    Ok(_) => Self::Reading(rx),
                    Err(e) => {
                        eprintln!("[drums] Cannot start catalog reader: {e}");
                        Self::Unavailable
                    }
                };
            }
            Self::Reading(rx) => match rx.try_recv() {
                Ok(Ok(index)) => {
                    eprintln!(
                        "[drums] Read {} charts, {} marked",
                        index.len(),
                        index.values().filter(|m| m.marked()).count()
                    );
                    *self = Self::Ready(index);
                }
                Ok(Err(e)) => {
                    eprintln!("[drums] Cannot read markers: {e}");
                    *self = Self::Unavailable;
                }
                Err(mpsc::TryRecvError::Disconnected) => *self = Self::Unavailable,
                Err(mpsc::TryRecvError::Empty) => (),
            },
            _ => (),
        }
    }

    pub fn get(&self, symbol: &str) -> Option<&Markers> {
        let Self::Ready(index) = self else {
            return None;
        };
        index.get(symbol).filter(|markers| markers.marked())
    }
}

fn load() -> io::Result<Index> {
    let root = std::env::var_os("PS3_VFS_ROOT").ok_or(io::ErrorKind::NotFound)?;
    let mut file = File::open(PathBuf::from(root).join("PS3_GAME/USRDIR/gen/main_ps3_6.ark"))?;
    scan(&mut file)
}

fn midi(reader: &mut impl Read) -> Option<Vec<u8>> {
    let mut bytes = vec![0; 14];
    reader.read_exact(&mut bytes).ok()?;
    if bytes[..8] != *b"MThd\0\0\0\x06" {
        return None;
    }
    let tracks = u16::from_be_bytes([bytes[10], bytes[11]]);
    if !(2..=128).contains(&tracks) {
        return None;
    }
    for _ in 0..tracks {
        let mut chunk = [0; 8];
        reader.read_exact(&mut chunk).ok()?;
        if &chunk[..4] != b"MTrk" {
            return None;
        }
        let size = u32::from_be_bytes(chunk[4..].try_into().ok()?) as usize;
        bytes.extend_from_slice(&chunk);
        let start = bytes.len();
        let end = start.checked_add(size)?;
        if end > 4 * 1024 * 1024 {
            return None;
        }
        bytes.resize(end, 0);
        reader.read_exact(&mut bytes[start..]).ok()?;
    }
    Some(bytes)
}

pub(super) fn scan(reader: &mut (impl Read + Seek)) -> io::Result<Index> {
    let mut index = Index::new();
    let mut block = vec![0; 1024 * 1024 + 3];
    let mut carry = 0;
    let mut candidates = 0;
    loop {
        let n = reader.read(&mut block[carry..])?;
        if n == 0 {
            break;
        }
        let end = n + carry;
        let resume = reader.stream_position()?;
        for position in memchr::memmem::find_iter(&block[..end], b"MThd") {
            candidates += 1;
            if candidates > 256 {
                return Err(io::ErrorKind::InvalidData.into());
            }
            reader.seek(SeekFrom::Start(resume - (end - position) as u64))?;
            if let Some((name, markers)) = midi(reader).and_then(|bytes| Markers::parse(&bytes))
                && index.insert(name, markers).is_some()
            {
                return Err(io::ErrorKind::InvalidData.into());
            }
            reader.seek(SeekFrom::Start(resume))?;
        }
        carry = end.min(3);
        block.copy_within(end - carry..end, 0);
    }
    Ok(index)
}
