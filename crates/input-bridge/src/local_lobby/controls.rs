use super::microphones::Focus;
use super::selector::Target;
mod microphone_navigation;
use super::{Family, LocalLobby, Member, Observation, PORT_COUNT, Seats, device};
use crate::instrument::Instrument;
use crate::menu::Cue;
use band_lobby::{Direction, Participant, PerformanceRole, SessionStatus};
use input_prompts::controls::Button;
#[cfg(test)]
mod tests;

const CONFIRM: u16 = Button::Cross as u16;
const BACK: u16 = Button::Circle as u16;
const START: u16 = Button::Start as u16;
const LEFT: u16 = Button::Left as u16;
const RIGHT: u16 = Button::Right as u16;
const UP: u16 = Button::Up as u16;
const DOWN: u16 = Button::Down as u16;
const NO_FAIL: u16 = Button::Select as u16;
const SELECTOR_BUTTONS: u16 = LEFT | RIGHT | UP | DOWN | CONFIRM | BACK | START | NO_FAIL;

/// Ready persists across screens. A confirmation is delivered once, after
/// the corresponding port has actually been admitted to the session.
#[derive(Clone, Copy, Default)]
pub(crate) struct RoleFeedback {
    pub ready: bool,
    pub just_confirmed: bool,
}

#[derive(Default)]
pub(super) struct SelectionControls {
    pub(super) cue: Option<Cue>,
    previous: [u16; PORT_COUNT],
    pending_join: [bool; PORT_COUNT],
    pending_confirmation: [Option<PerformanceRole>; PORT_COUNT],
    pub(super) drafting: [bool; PORT_COUNT],
    pub(super) hover: Option<Target>,
    pub(super) pressed: Option<Target>,
    pub(super) click: Option<Target>,
    pub(super) mic_focus: [Option<Focus>; PORT_COUNT],
}

impl SelectionControls {
    pub(super) fn reset(&mut self, port: usize) {
        self.mic_focus[port] = None;
        self.previous[port] = SELECTOR_BUTTONS;
        self.pending_confirmation[port] = None;
        self.pending_join[port] = false;
    }
    pub(super) fn acknowledge(&mut self, port: usize) {
        self.drafting[port] = false;
        self.pending_join[port] = false;
    }
}

impl Family {
    // Local Quickplay's native difficulty panels have fixed capabilities.
    // Either string seat can play bass or guitar, regardless of PC layout.
    pub(super) fn supports_in_seat(self, role: PerformanceRole, seat: usize) -> bool {
        self.supports(role)
            && matches!(
                (self, seat),
                (Self::Strings, 0 | 3) | (Self::Drums, 1) | (Self::Vocals, 2)
            )
    }

    fn supports(self, role: PerformanceRole) -> bool {
        matches!(
            (self, role),
            (
                Self::Strings,
                PerformanceRole::Guitar | PerformanceRole::Bass
            ) | (Self::Drums, PerformanceRole::Drums)
                | (Self::Vocals, PerformanceRole::Vocals)
        )
    }
}

impl LocalLobby {
    /// Consume local changes once. Commands forwarded to the native menu
    /// already play their own confirmation and back sounds.
    pub(crate) fn take_selector_cue(&mut self) -> Option<Cue> {
        let cue = self.controls.cue.take()?;
        (!self.busy && self.active().is_some()).then_some(cue)
    }

    /// The base family supplies cells that have no instrument-specific command.
    pub(crate) fn prompt_source(&self, port: usize) -> input_prompts::controls::Device {
        if self.midi_sources[port].is_some() {
            input_prompts::controls::Device::Keyboard
        } else {
            self.profiles.prompts(port)
        }
    }

    /// Native shared commands belong to the leader. Selector-specific
    /// commands display all participating control families together.
    pub(crate) fn shared_prompts(&self) -> Option<input_prompts::controls::Device> {
        self.shared_port().map(|port| self.prompt_source(port))
    }

    pub(crate) fn shared_port(&self) -> Option<usize> {
        if !self.local
            || !matches!(
                self.last,
                Observation::Lobby(_) | Observation::Songs | Observation::Parts(..)
            )
        {
            return None;
        }
        let Some(leader) = self.model.leader() else {
            return self.active().map(|_| 0);
        };
        (0..PORT_COUNT).find(|&port| self.player(port).is_some_and(|player| player.id == leader))
    }

    pub(crate) fn player(&self, port: usize) -> Option<&Participant> {
        self.model
            .participant(self.model.controller_owner(device(port))?)
            .ok()
    }

    pub(crate) fn instrument(&self, port: usize, default: Instrument) -> Instrument {
        // Browsing roles must not look like hot-plugging a drum kit. The
        // pending join waits for the game to acknowledge a confirmed change.
        if self.playing_drums == Some(port)
            || self.local
                && self
                    .player(port)
                    .is_some_and(|p| p.ready && p.role == PerformanceRole::Drums)
        {
            Instrument::Drums
        } else if self.local && self.vocal_owner() == Some(port) {
            Instrument::Gamepad
        } else {
            default
        }
    }

    pub(crate) fn active(&self) -> Option<Seats> {
        match self.last {
            Observation::Lobby(seats) if self.local && self.anchors.is_some() => Some(seats),
            _ => None,
        }
    }

    pub(super) fn is_admitted(&self, port: usize, role: PerformanceRole, seats: &Seats) -> bool {
        self.model.devices().controller(device(port)).is_some()
            && seats.iter().enumerate().any(|(seat, user)| {
                user.is_some_and(|user| {
                    user.port == port && user.family.supports_in_seat(role, seat)
                })
            })
    }

    /// A native string seat can accept either instrument. Only a confirmed
    /// role with a matching connected participant lights its visual column.
    pub(crate) fn take_role_feedback(&mut self) -> [RoleFeedback; 4] {
        let Some(seats) = self.active() else {
            return [RoleFeedback::default(); 4];
        };
        PerformanceRole::ALL.map(|role| {
            let mut feedback = RoleFeedback::default();
            for port in 0..PORT_COUNT {
                if self
                    .player(port)
                    .is_some_and(|player| player.ready && player.role == role)
                    && self.is_admitted(port, role, &seats)
                {
                    feedback.ready = true;
                    feedback.just_confirmed |=
                        self.controls.pending_confirmation[port].take() == Some(role);
                }
            }
            feedback
        })
    }

    pub(super) fn can_start(&self, port: usize, seats: &Seats) -> bool {
        let Some(player) = self.player(port) else {
            return false;
        };
        !self.busy
            && (self.vocal_owner().is_none() || self.microphones.started())
            && self
                .model
                .request_start(player.id, SessionStatus::Idle)
                .is_ok()
            && self.model.participants().len() == seats.iter().flatten().count()
            && seats.iter().enumerate().all(|(seat, member)| {
                member.is_none_or(|user| {
                    self.player(user.port)
                        .is_some_and(|player| user.family.supports_in_seat(player.role, seat))
                })
            })
    }

    // The device claims a PC position first. The native session sees a join
    // only after the role is reserved. A held join cannot also mark Ready.
    pub(crate) fn route(&mut self, port: usize, buttons: u16) -> u16 {
        let Some(previous) = self.controls.previous.get_mut(port) else {
            return buttons;
        };
        let mut edge = buttons & !*previous;
        *previous = buttons;
        let Some(seats) = self.active() else {
            if matches!(self.last, Observation::Title(_))
                && self.midi_menus[port]
                    .as_ref()
                    .is_some_and(|menu| menu.hints.start.is_none())
                && buttons & CONFIRM != 0
            {
                return (buttons & !CONFIRM) | START;
            }
            return buttons;
        };
        if self.busy {
            return 0;
        }
        let member = seats.iter().flatten().find(|user| user.port == port);
        let mut click = None;
        if port == 0
            && let Some(target) = self.controls.click.take()
        {
            match target {
                Target::Microphone(action) => {
                    self.apply_microphone(action, None);
                    return 0;
                }
                Target::Role(role) => click = Some(role),
                Target::Move(Direction::Left) => edge |= LEFT,
                Target::Move(Direction::Right) => edge |= RIGHT,
                Target::Confirm => edge |= CONFIRM,
                Target::Start => edge |= START,
            }
        }
        let previous_role = self.player(port).map(|player| player.role);
        if self.navigate_microphones(port, edge, click) {
            return 0;
        }
        let pulse = self.command(port, edge, click, member, &seats);
        if pulse == 0 {
            let role = self.player(port).map(|player| player.role);
            if previous_role != role {
                self.controls.cue = Some(match (previous_role, role) {
                    (None, _) => Cue::Select,
                    (_, None) => Cue::Back,
                    _ => Cue::Focus,
                });
            }
        }
        if (edge != 0 || click.is_some()) && super::trace_enabled() {
            eprintln!(
                "[selector] port={port} input={edge:x} role={:?} ready={} report={pulse:x}",
                self.player(port).map(|p| p.role),
                self.player(port).is_some_and(|p| p.ready)
            );
        }
        // Only deliberate commands may reach MatchmakingSlot. A raw button
        // can also be a fret on the virtual instrument, even before joining.
        pulse
    }

    fn command(
        &mut self,
        port: usize,
        edge: u16,
        click: Option<PerformanceRole>,
        member: Option<&Member>,
        seats: &Seats,
    ) -> u16 {
        let id = device(port);
        if edge & BACK != 0 {
            self.controls.pending_join[port] = false;
            self.controls.pending_confirmation[port] = None;
            let Some(player) = self.player(port).copied() else {
                return if self.model.participants().is_empty() {
                    BACK
                } else {
                    0
                };
            };
            self.controls.drafting[port] = true;
            if port == 0 {
                self.controls.hover = None;
                self.controls.pressed = None;
            }
            if player.ready || member.is_none() {
                let _ = self.model.back(player.id);
            }
            return if member.is_some() { BACK } else { 0 };
        }
        // Only explicit join buttons activate a device. Neither navigation
        // nor a held join button may move, confirm or start on this poll.
        let Some(player) = self.player(port).copied() else {
            if edge & CONFIRM != 0 || (port != 0 && edge & START != 0) {
                let _ = self.model.join(id);
            }
            return 0;
        };
        if self.controls.pending_join[port] && player.ready {
            return self.request_join(port, player.role);
        }
        // Four-pad kits have no Start key. Test a new edge only after the
        // guest has admitted this player, never the hit that reserved the seat.
        let repeat_confirm = player.ready
            && member.is_some()
            && edge & CONFIRM != 0
            && self.midi_menus[port]
                .as_ref()
                .is_some_and(|menu| menu.hints.start.is_none());
        if edge & START != 0 || repeat_confirm {
            if self.can_start(port, seats) {
                self.parts = self.assignments(seats);
                self.playing_drums = seats
                    .iter()
                    .flatten()
                    .find(|user| user.family == Family::Drums)
                    .map(|user| user.port);
                return START;
            }
            return 0;
        }
        if click.is_none() && edge & (CONFIRM | LEFT | RIGHT) == 0 {
            return edge & NO_FAIL;
        }
        if !player.ready {
            if let Some(role) = click {
                if role != player.role {
                    let _ = self.model.select(player.id, role);
                    return 0;
                }
            } else if edge & (LEFT | RIGHT) != 0 {
                let direction = if edge & LEFT != 0 {
                    Direction::Left
                } else {
                    Direction::Right
                };
                let _ = self.model.move_selection(player.id, direction);
                return 0;
            }
            if player.role == PerformanceRole::Vocals && !self.reserve_voice(player.id) {
                return 0;
            }
            if self.model.confirm(player.id).is_err() {
                return 0;
            }
            self.controls.pending_confirmation[port] = Some(player.role);
        }
        if member.is_none() && (edge & CONFIRM != 0 || click.is_some()) {
            self.request_join(port, player.role)
        } else {
            0
        }
    }

    // A fast confirmation may arrive while the guest still offers the
    // previous instrument's seat. Keep one edge until the refresh succeeds.
    fn request_join(&mut self, port: usize, role: PerformanceRole) -> u16 {
        let waiting = self
            .seat_profiles
            .and_then(|profiles| profiles[port])
            .map_or(self.controls.pending_join[port], |family| {
                !family.supports(role)
            });
        // Native matchmaking rejects a singer until cellMic has started.
        let waiting = waiting || role == PerformanceRole::Vocals && !self.microphones.started();
        self.controls.pending_join[port] = waiting;
        if waiting { 0 } else { CONFIRM }
    }
}
