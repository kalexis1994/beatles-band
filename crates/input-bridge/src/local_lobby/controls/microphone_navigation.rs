use super::{
    BACK, CONFIRM, Cue, DOWN, Direction, Focus, LEFT, LocalLobby, PerformanceRole, RIGHT, UP,
};
use crate::local_lobby::microphones::Command;

use super::{PORT_COUNT, device};
use band_lobby::{MicrophoneChannel, ParticipantId};

// One controller operates the native vocal seat, even with three microphones.
impl LocalLobby {
    pub(crate) fn vocal_owner(&self) -> Option<usize> {
        (0..PORT_COUNT).find(|&port| {
            self.player(port)
                .is_some_and(|p| p.ready && p.role == PerformanceRole::Vocals)
        })
    }

    pub(super) fn reserve_voice(&mut self, id: ParticipantId) -> bool {
        if self.vocal_owner().is_some() {
            return false;
        }
        if self.microphones.primary().is_none()
            && let Some(add) = self.microphones.add()
        {
            self.microphones.apply(add);
        }
        self.bind_voice(id)
    }

    fn bind_voice(&mut self, id: ParticipantId) -> bool {
        let Some(endpoint) = self.microphones.primary() else {
            return false;
        };
        self.model
            .assign_microphone(
                id,
                MicrophoneChannel {
                    endpoint: endpoint.0,
                    channel: 0,
                },
            )
            .is_ok()
    }

    fn join_solo_singer(&mut self, port: usize) {
        if self.model.participants().is_empty() && self.model.join(device(port)).is_err() {
            return;
        }
        let Some(player) = self.player(port).copied() else {
            return;
        };
        if player.ready
            || (self.model.participants().len() > 1 && player.role != PerformanceRole::Vocals)
        {
            return;
        }
        if self
            .model
            .select(player.id, PerformanceRole::Vocals)
            .is_ok()
            && self.reserve_voice(player.id)
            && self.model.confirm(player.id).is_ok()
        {
            self.controls.pending_confirmation[port] = Some(PerformanceRole::Vocals);
            self.controls.pending_join[port] = true;
        }
    }
    pub(super) fn navigate_microphones(
        &mut self,
        port: usize,
        edge: u16,
        click: Option<PerformanceRole>,
    ) -> bool {
        if self.player(port).is_none() {
            return false;
        }
        let focus = self.controls.mic_focus[port];
        let direction = if edge & LEFT != 0 {
            Some(Direction::Left)
        } else if edge & RIGHT != 0 {
            Some(Direction::Right)
        } else {
            None
        };
        if click.is_some() {
            self.controls.mic_focus[port] = None;
            return false;
        }
        if edge & BACK != 0 {
            self.controls.mic_focus[port] = None;
            if matches!(
                focus,
                Some(Focus::Device(_) | Focus::Remove(_) | Focus::Add)
            ) {
                self.controls.cue = Some(Cue::Back);
                return true;
            }
            return false;
        }
        if edge & (UP | DOWN) != 0 {
            let next = self
                .microphones
                .next(focus.unwrap_or(Focus::Column), edge & DOWN != 0);
            if next != Focus::Column {
                self.focus_microphone(port, next);
            }
            return true;
        }
        let Some(focus) = focus else {
            return false;
        };
        if let Some(direction) = direction {
            match focus {
                Focus::Column => {
                    self.controls.mic_focus[port] = None;
                    return false;
                }
                Focus::Device(id) => {
                    if let Some(action) = self.microphones.switch(id, direction) {
                        self.apply_microphone(action, Some(port));
                    }
                }
                Focus::Remove(_) | Focus::Add => {}
            }
            return true;
        }
        if edge & CONFIRM == 0 {
            return false;
        }
        let action = match focus {
            Focus::Column | Focus::Add => self.microphones.add(),
            Focus::Device(id) => self.microphones.switch(id, Direction::Right),
            Focus::Remove(id) => Some(Command::Remove(id)),
        };
        if let Some(action) = action {
            self.apply_microphone(action, Some(port));
        } else if focus == Focus::Column {
            self.focus_microphone(port, self.microphones.first());
        }
        true
    }

    fn focus_microphone(&mut self, port: usize, focus: Focus) {
        if self.controls.mic_focus[port] != Some(focus) {
            self.controls.cue = Some(Cue::Focus);
            self.controls.mic_focus[port] = Some(focus);
        }
    }

    pub(super) fn apply_microphone(&mut self, action: Command, port: Option<usize>) {
        if !self.microphones.apply(action) {
            return;
        }
        if let Some(owner) = self.vocal_owner() {
            if let Some(id) = self.player(owner).map(|player| player.id) {
                if self.bind_voice(id) {
                    let _ = self.model.confirm(id);
                } else {
                    let _ = self.model.back(id);
                    self.controls.pending_join[owner] = false;
                    self.controls.pending_confirmation[owner] = None;
                }
            }
        } else if matches!(action, Command::Add(_)) {
            self.join_solo_singer(port.unwrap_or(0));
        }
        let first = self.microphones.first();
        for focus in self.controls.mic_focus.iter_mut().flatten() {
            match *focus {
                Focus::Device(id) | Focus::Remove(id)
                    if !self.microphones.slots.iter().any(|e| e.id == id) =>
                {
                    *focus = first
                }
                Focus::Add if self.microphones.add().is_none() => *focus = first,
                _ => {}
            }
        }
        // After adding a mic, return the shared Confirm/Continue button to
        // the ready player. Explicit navigation can re-enter device editing.
        self.controls.mic_focus[port.unwrap_or(0)] = port.and_then(|owner| match action {
            Command::Add(_)
                if self.confirm_continues(owner) && self.player(owner).is_some_and(|p| p.ready) =>
            {
                None
            }
            Command::Add(id) | Command::Switch(_, _, id) => Some(Focus::Device(id)),
            Command::Remove(_) => Some(first),
        });
        self.controls.cue = Some(if matches!(action, Command::Remove(_)) {
            Cue::Back
        } else {
            Cue::Select
        });
    }
}
