//! Carry one confirmed lineup through song selection. Focus the matching
//! native button first. Confirm only on a later poll that observes that focus.
use super::{Family, LocalLobby, Observation, PORT_COUNT, Seats};
use crate::menu::Action;
use band_lobby::PerformanceRole;
use input_prompts::controls::Button;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct PartMenu {
    pub directory: u32,
    pub guitar: u32,
    pub bass: u32,
    pub focus: u32,
}

#[derive(Clone, Copy)]
struct Assignment {
    user: [u8; 16],
    role: PerformanceRole,
    selection: PartSelection,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PartSelection {
    Pending,
    Submitted,
    Manual,
}

#[derive(Default)]
pub(super) struct PartAssignments {
    by_port: [Option<Assignment>; PORT_COUNT],
    column_centers: Option<[f32; 4]>,
}

impl PartAssignments {
    pub(super) fn owners(&self) -> impl Iterator<Item = (usize, [u8; 16])> + '_ {
        self.by_port
            .iter()
            .enumerate()
            .filter_map(|(port, part)| part.map(|assignment| (port, assignment.user)))
    }
}

impl LocalLobby {
    pub(super) fn assignments(&self, seats: &Seats) -> PartAssignments {
        let mut parts = PartAssignments {
            column_centers: self.anchors.map(|anchors| anchors.map(|[x, _]| x)),
            ..Default::default()
        };
        for member in seats.iter().flatten() {
            if let Some(player) = self.player(member.port) {
                parts.by_port[member.port] = Some(Assignment {
                    user: member.id,
                    role: player.role,
                    selection: if member.family == Family::Strings {
                        PartSelection::Pending
                    } else {
                        PartSelection::Manual
                    },
                });
            }
        }
        parts
    }

    /// Native panel indices follow the session seats. Keep each panel bound
    /// to its owner, even when the port, seat and role have different indices.
    pub(crate) fn difficulty_columns(&self, seats: &Seats) -> Option<[Option<usize>; 4]> {
        let mut columns = [None; 4];
        for (index, seat) in seats.iter().enumerate() {
            let Some(member) = seat else { continue };
            let assignment = self.parts.by_port.get(member.port)?.as_ref()?;
            let role = member.track.unwrap_or(assignment.role);
            if assignment.user != member.id || !member.family.supports_in_seat(role, index) {
                return None;
            }
            let column = PerformanceRole::ALL.iter().position(|&r| r == role)?;
            if columns.contains(&Some(column)) {
                return None;
            }
            columns[index] = Some(column);
        }
        columns.iter().any(Option::is_some).then_some(columns)
    }

    /// Only the confirmed desktop participant can point at a difficulty.
    /// The native seat can differ from both the port and the displayed column.
    pub(crate) fn desktop_difficulty_seat(&self, seats: &Seats) -> Option<usize> {
        self.difficulty_columns(seats)?;
        seats.iter().position(|seat| {
            seat.is_some_and(|member| {
                member.port == 0 && member.track.is_some() && !member.ready_to_load
            })
        })
    }

    /// Capture layout from the confirmed stage once. Coordinates only place
    /// the panels after resolving identity by session ID, port and role.
    pub(crate) fn difficulty_anchors(&self, seats: &Seats) -> Option<[Option<f32>; 4]> {
        let centers = self.parts.column_centers?;
        Some(
            self.difficulty_columns(seats)?
                .map(|column| column.map(|i| centers[i])),
        )
    }

    /// Shared native prompts already use the leader's profile. Only replace
    /// a handedness label when its seat owner needs another button.
    pub(crate) fn style_devices(
        &self,
        seats: &Seats,
    ) -> [Option<input_prompts::controls::Device>; 4] {
        if self.difficulty_columns(seats).is_none() {
            return [None; 4];
        }
        let shared = self.shared_prompts();
        seats.map(|seat| {
            let member = seat?;
            let device = self.profiles.prompts(member.port);
            (member.family == Family::Strings && Some(device) != shared).then_some(device)
        })
    }

    pub(crate) fn part_input(&mut self, port: usize, raw: u16) -> Option<(u16, Action)> {
        if self.busy {
            return None;
        }
        let Observation::Parts(seats, menus) = self.last else {
            return None;
        };
        let part = self.parts.by_port.get_mut(port)?.as_mut()?;
        if part.selection == PartSelection::Manual {
            return None;
        }
        let (index, member) = seats.iter().enumerate().find_map(|(i, seat)| {
            seat.filter(|user| user.port == port && user.id == part.user)
                .map(|user| (i, user))
        })?;
        if let Some(track) = member.track {
            if super::trace_enabled() {
                eprintln!(
                    "[selector] port={port} requested={:?} assigned={track:?}",
                    part.role
                );
            }
            // Leave subsequent difficulty input and manual Back to the game.
            part.selection = PartSelection::Manual;
            return None;
        }
        if raw & Button::Circle as u16 != 0 {
            part.selection = PartSelection::Manual;
            return None;
        }
        let menu = menus[index]?;
        let target = match part.role {
            PerformanceRole::Bass => menu.bass,
            PerformanceRole::Guitar => menu.guitar,
            _ => return None,
        };
        if part.selection == PartSelection::Submitted {
            return None;
        }
        if menu.focus != target {
            return Some((
                0,
                Action::Focus {
                    directory: menu.directory,
                    component: target,
                },
            ));
        }
        part.selection = PartSelection::Submitted;
        Some((Button::Cross as u16, Action::None))
    }
}
