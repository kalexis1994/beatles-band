//! Marker geometry shared by the SVG renderer and pointer hit testing.
use super::{Direction, Status, Token, View};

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
            .filter_map(move |(port, token)| Some((port, token.filter(|t| t.role == role)?)))
            .enumerate()
            .map(move |(row, (port, token))| Marker {
                port,
                token,
                y: self.anchors[column][1] + 190 + row * 51,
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
