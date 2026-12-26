use crate::{BandLobby, DeviceId, Direction, LobbyError};

/// One device's logical buttons after applying its bindings. The host
/// combines keyboard and mouse only, keeping each controller independent.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct LobbyButtons {
    pub left: bool,
    pub right: bool,
    pub confirm: bool,
    pub back: bool,
}

impl LobbyButtons {
    /// On reconnection each button must be seen released before use.
    pub(crate) const HELD: Self = Self {
        left: true,
        right: true,
        confirm: true,
        back: true,
    };
}

impl BandLobby {
    /// Submit every sample, including neutral ones. Process devices in a
    /// stable order when several arrive together. Failed presses are consumed
    /// so a held button cannot claim a reservation released by someone else.
    pub fn update_buttons(
        &mut self,
        device: DeviceId,
        buttons: LobbyButtons,
    ) -> Result<(), LobbyError> {
        let previous = self.devices.sample(device, buttons)?;
        let confirm = buttons.confirm && !previous.confirm;
        let Some(id) = self.controller_owner(device) else {
            if confirm && !buttons.back {
                self.join(device)?;
            }
            return Ok(());
        };

        // One transition per sample. Back wins over movement and confirmation.
        if buttons.back {
            if !previous.back {
                self.back(id)?;
            }
            return Ok(());
        }
        if self.participant(id)?.ready {
            return Ok(());
        }
        match (buttons.left, buttons.right) {
            (true, false) if !previous.left => self.move_selection(id, Direction::Left),
            (false, true) if !previous.right => self.move_selection(id, Direction::Right),
            (true, true) => Ok(()),
            _ if confirm => self.confirm(id),
            _ => Ok(()),
        }
    }
}
