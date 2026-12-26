//! Mirror confirmed native membership. PC reservations and readiness are
//! independent of the native track and difficulty confirmation.
use band_lobby::{BandLobby, ControlDevice, DeviceId, DeviceKind, LobbyError, PerformanceRole};
use std::sync::LazyLock;

#[cfg(test)]
mod tests;

pub(crate) const PORT_COUNT: usize = 4;
pub(crate) type Seats = [Option<Member>; 4];

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct Member {
    pub id: [u8; 16],
    pub port: usize,
    pub family: Family,
    pub track: Option<PerformanceRole>,
    pub ready_to_load: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Family {
    Strings,
    Drums,
    Vocals,
    Unassigned,
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Observation {
    #[default]
    Unavailable,
    Outside,
    Lobby(Seats),
}

#[derive(Default)]
pub(crate) struct LocalLobby {
    model: BandLobby,
    last: Observation,
    connections_changed: bool,
}

// The Windows backend supplies stable XInput slots for this session.
// Reserve a separate identity for the keyboard and mouse pair.
fn device(port: usize) -> DeviceId {
    if port == 0 {
        DeviceId(1)
    } else {
        DeviceId(0x100 + (port - 1) as u64)
    }
}

impl LocalLobby {
    pub fn connection(&mut self, port: usize, kind: Option<DeviceKind>) {
        let id = device(port);
        if self.model.devices().controller(id).map(|c| c.kind) == kind {
            return;
        }
        self.connections_changed = true;
        if let Some(kind) = kind {
            use PerformanceRole::*;
            let bindings: &[_] = match kind {
                DeviceKind::Drums => &[Drums],
                _ => &[Guitar, Bass],
            };
            self.model
                .connect_controller(ControlDevice::new(id, kind, bindings.iter().copied()));
        } else {
            self.model.disconnect_controller(id);
        }
    }

    pub fn observe(&mut self, next: Observation) {
        if next == Observation::Unavailable || (next == self.last && !self.connections_changed) {
            return;
        }
        let previous = self.last;
        if let Err(error) = self.reconcile(next) {
            eprintln!("[lobby] Could not update local membership: {error:?}");
            return;
        }
        self.last = next;
        self.connections_changed = false;
        static TRACE: LazyLock<bool> =
            LazyLock::new(|| std::env::var("BAND_LOBBY_TRACE").as_deref() == Ok("1"));
        if *TRACE {
            match next {
                Observation::Lobby(seats) => {
                    eprintln!("[lobby] participants={}", self.model.participants().len());
                    for (seat, member) in seats.iter().enumerate() {
                        if let Some(user) = member {
                            let owner = self.model.controller_owner(device(user.port));
                            eprintln!(
                                "[lobby] seat={seat} port={} owner={owner:?} family={:?} track={:?} load={}",
                                user.port, user.family, user.track, user.ready_to_load
                            );
                        }
                    }
                }
                _ if matches!(previous, Observation::Lobby(_)) => {
                    eprintln!("[lobby] snapshot inactive")
                }
                _ => {}
            }
        }
    }

    fn reconcile(&mut self, next: Observation) -> Result<(), LobbyError> {
        let seats = match next {
            Observation::Unavailable => return Ok(()),
            Observation::Outside => [None; 4],
            Observation::Lobby(seats) => seats,
        };
        if let Observation::Lobby(old) = self.last {
            for user in old.iter().flatten() {
                if !contains(&seats, user)
                    && let Some(owner) = self.model.controller_owner(device(user.port))
                {
                    self.model.back(owner)?;
                }
            }
        }
        for user in seats.iter().flatten() {
            let id = device(user.port);
            if self.model.devices().controller(id).is_some()
                && self.model.controller_owner(id).is_none()
            {
                self.model.join(id)?;
            }
        }
        Ok(())
    }
}

fn contains(seats: &Seats, user: &Member) -> bool {
    seats
        .iter()
        .flatten()
        .any(|new| new.port == user.port && new.id == user.id)
}
