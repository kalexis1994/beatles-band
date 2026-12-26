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
    submitted: bool,
}

#[derive(Default)]
pub(super) struct PartAssignments([Option<Assignment>; PORT_COUNT]);

impl LocalLobby {
    pub(super) fn assignments(&self, seats: &Seats) -> PartAssignments {
        let mut parts = PartAssignments::default();
        for member in seats
            .iter()
            .flatten()
            .filter(|m| m.family == Family::Strings)
        {
            if let Some(player) = self.player(member.port) {
                parts.0[member.port] = Some(Assignment {
                    user: member.id,
                    role: player.role,
                    submitted: false,
                });
            }
        }
        parts
    }

    pub(crate) fn part_input(&mut self, port: usize, raw: u16) -> Option<(u16, Action)> {
        if self.busy {
            return None;
        }
        let Observation::Parts(seats, menus) = self.last else {
            return None;
        };
        let slot = self.parts.0.get_mut(port)?;
        let part = slot.as_mut()?;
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
            *slot = None;
            return None;
        }
        if raw & Button::Circle as u16 != 0 {
            *slot = None;
            return None;
        }
        let menu = menus[index]?;
        let target = match part.role {
            PerformanceRole::Bass => menu.bass,
            PerformanceRole::Guitar => menu.guitar,
            _ => return None,
        };
        if part.submitted {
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
        part.submitted = true;
        Some((Button::Cross as u16, Action::None))
    }
}
