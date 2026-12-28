//! Marker geometry shared by the SVG renderer and pointer hit testing.
use super::{Direction, Status, Token, View};

const ROW_SPACING: usize = 51;
pub(super) const HALF_WIDTH: usize = 126;

pub(super) struct Marker {
    pub port: usize,
    pub token: Token,
    pub y: usize,
}

impl View {
    pub(super) fn markers(self, column: usize) -> impl Iterator<Item = Marker> {
        let role = super::ROLES[column];
        self.tokens
            .into_iter()
            .enumerate()
            .filter_map(move |(port, token)| {
                Some((
                    port,
                    token.filter(|t| {
                        role != band_lobby::PerformanceRole::Vocals && t.role == role
                    })?,
                ))
            })
            .enumerate()
            .map(move |(row, (port, token))| Marker {
                port,
                token,
                y: self.anchors[column][1] + 190 + row * ROW_SPACING,
            })
    }
}

impl Marker {
    pub(super) fn can_move(&self, direction: Direction) -> bool {
        matches!(
            self.token.status,
            Status::Selecting | Status::Occupied | Status::Unavailable
        ) && self.token.role.adjacent(direction).is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Direction::*;
    use Status::*;
    use band_lobby::PerformanceRole::*;

    #[test]
    fn vocals_have_focus_and_keep_the_leader_without_a_player_marker() {
        use crate::local_lobby::{LocalLobby, Observation, device};
        use band_lobby::DeviceKind;
        let mut lobby = LocalLobby::default();
        lobby.connection(0, Some(DeviceKind::KeyboardMouse));
        lobby.observe(Observation::LocalMenu);
        lobby.anchors = Some([[0.24, 0.2], [0.41, 0.2], [0.58, 0.2], [0.75, 0.2]]);
        lobby.observe(Observation::Lobby([None; 4]));
        let player = lobby.model.join(device(0)).unwrap();
        lobby.model.select(player, Vocals).unwrap();
        let mut view = lobby.view().unwrap();
        assert!(view.vocals.focused());
        assert_eq!(view.leader, Some(0));
        for status in [
            Selecting,
            Unavailable,
            Occupied,
            Joining,
            Ready,
            Disconnected,
        ] {
            view.tokens[0].as_mut().unwrap().status = status;
            assert_eq!((0..4).flat_map(|column| view.markers(column)).count(), 0);
        }
        for role in [Drums, Guitar] {
            lobby.model.select(player, role).unwrap();
            let view = lobby.view().unwrap();
            assert!(!view.vocals.focused());
            let markers = (0..4)
                .flat_map(|column| view.markers(column))
                .collect::<Vec<_>>();
            assert_eq!(markers.len(), 1);
            assert_eq!(markers[0].token.role, role);
        }
    }

    #[test]
    fn only_available_directions_are_drawn_and_locked_players_have_none() {
        for (role, status, expected) in [
            (Guitar, Selecting, [true, false]),
            (Bass, Occupied, [false, true]),
            (Drums, Selecting, [true, true]),
            (Vocals, Unavailable, [true, true]),
            (Bass, Ready, [false, false]),
            (Bass, Joining, [false, false]),
            (Bass, Disconnected, [false, false]),
        ] {
            let marker = Marker {
                port: 0,
                token: Token {
                    role,
                    status,
                    icon: input_prompts::device_icons::DeviceIcon::Keyboard,
                },
                y: 383,
            };
            assert_eq!([Left, Right].map(|d| marker.can_move(d)), expected);
        }
    }
}
