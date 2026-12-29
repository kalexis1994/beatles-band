//! BLES00532 Ps3ContentMgr. Only the main menu's PPU thread sends
//! messages. The worker prepares the pack without borrowing guest memory.
use crate::menu::{dispatch::Guest, guest_message};
use song_library::{Entry, quickplay::Report};
use std::{
    sync::{
        Arc,
        mpsc::{self, Receiver, TryRecvError},
    },
    time::{Duration, Instant},
};

#[cfg(test)]
mod tests;

const MANAGER: u32 = 0x00cb_51e8;
const VTABLE: u32 = 0x00b0_8bb0;
const PHASE: u32 = MANAGER + 0x28;
// ContentMgr::RefreshDone checks phase 1. The PS3 implementation moves
// through the scan and callback phases before returning to that value.
const COMPLETE: u32 = 1;
const HANDLE: u32 = 0x0054_e290;
const STORAGE_CHANGED: u32 = 0x00a5_dc90;
const START_REFRESH: u32 = 0x00a5_db98;

pub(in crate::menu) fn readable(address: u32, length: usize) -> bool {
    length == 4 && matches!(address, MANAGER | PHASE)
}

fn phase(guest: &impl Guest) -> Option<u32> {
    if guest.word(MANAGER)? != VTABLE {
        return None;
    }
    guest.word(PHASE)
}

fn send(guest: &impl Guest, name: u32) -> Option<()> {
    guest_message::with_message(guest, 2, name, |array, result, node, symbol| {
        if !guest.initialize(node, &symbol.to_be_bytes())
            || !guest.initialize(node.checked_add(4)?, &5u32.to_be_bytes())
        {
            return None;
        }
        guest.call(HANDLE, [result.into(), MANAGER.into(), array.into(), 0])?;
        Some(())
    })
}

fn rescan(guest: &impl Guest) -> Option<()> {
    if phase(guest)? != COMPLETE {
        return None;
    }
    // A bare start_refresh is ignored when storage is considered clean.
    send(guest, STORAGE_CHANGED)?;
    send(guest, START_REFRESH)?;
    matches!(phase(guest)?, 2..=5).then_some(())
}

pub(super) enum Progress {
    Pending,
    Complete(Report),
    RestartRequired,
}

#[derive(Default)]
pub(super) enum Refresh {
    #[default]
    Requested,
    Preparing(Receiver<Option<Report>>),
    Scanning(Report, Instant),
}

impl Refresh {
    pub(super) fn poll(&mut self, guest: &impl Guest, entries: &Arc<[Entry]>) -> Progress {
        self.advance(guest, entries, Instant::now())
            .unwrap_or(Progress::RestartRequired)
    }

    fn advance(
        &mut self,
        guest: &impl Guest,
        entries: &Arc<[Entry]>,
        now: Instant,
    ) -> Option<Progress> {
        match self {
            Self::Requested => {
                let current = phase(guest);
                eprintln!("[songs] Requesting live refresh phase={current:?}");
                if current != Some(COMPLETE) {
                    return None;
                }
                let entries = entries.clone();
                let (sender, receiver) = mpsc::channel();
                std::thread::Builder::new()
                    .name("quickplay-content".into())
                    .spawn(move || {
                        let result = crate::song_content::refresh(&entries);
                        if let Err(error) = &result {
                            eprintln!("[songs] Live preparation failed: {error:?}");
                        }
                        let _ = sender.send(result.ok());
                    })
                    .ok()?;
                *self = Self::Preparing(receiver);
            }
            Self::Preparing(receiver) => match receiver.try_recv() {
                Ok(Some(report)) => {
                    rescan(guest)?;
                    eprintln!("[songs] Content scan started");
                    *self = Self::Scanning(report, now);
                }
                Ok(None) | Err(TryRecvError::Disconnected) => return None,
                Err(TryRecvError::Empty) => {}
            },
            Self::Scanning(report, start) => match phase(guest)? {
                COMPLETE => return Some(Progress::Complete(std::mem::take(report))),
                2..=5 if now.saturating_duration_since(*start) < Duration::from_secs(30) => {}
                _ => return None,
            },
        }
        Some(Progress::Pending)
    }
}
