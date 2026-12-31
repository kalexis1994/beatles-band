//! Keep the face axes vertical and horizontal. Perspective only changes
//! the apparent width and the depth of the visible rim, never the roll.
use super::{Point, Transform};

const PITCH: f32 = 23_f32.to_radians();
const SIDE_YAW: f32 = 10_f32.to_radians();
const HALF_THICKNESS: f32 = 0.30;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in super::super) enum View {
    Left,
    Center,
    Right,
}

impl View {
    pub(in super::super) fn for_strings(lines: [[Point; 2]; 3]) -> [Self; 3] {
        // Follow the projected direction of the track's transverse axis
        // when the camera or the player's layout is mirrored.
        let across = lines[2][0][0] - lines[0][0][0];
        if across < 0. {
            [Self::Right, Self::Center, Self::Left]
        } else {
            [Self::Left, Self::Center, Self::Right]
        }
    }

    /// Oblique extrusion leaves the two enamel halves level. Move the
    /// back of each outer pick towards the center to expose its inner wall.
    /// Use this same plane to project the markings onto the front face.
    pub(super) fn plane(self, depth: f32) -> Transform {
        let yaw = match self {
            Self::Left => -SIDE_YAW,
            Self::Center => 0.,
            Self::Right => SIDE_YAW,
        };
        let (sin, cos) = yaw.sin_cos();
        Transform::from_row(
            cos,
            0.,
            0.,
            PITCH.cos(),
            depth * HALF_THICKNESS * sin,
            depth * HALF_THICKNESS * PITCH.sin() * cos,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_face_stays_upright_and_only_the_inner_wall_changes_sides() {
        for scale in [0.1, 0.2, -0.2] {
            let lines =
                [-1., 0., 1.].map(|i| [[0.63 + i * scale, 0.85], [0.65 + i * scale * 0.3, 0.23]]);
            let [left, center, right] = View::for_strings(lines);
            assert_eq!(center, View::Center);
            assert_eq!(center.plane(1.).tx, 0.);
            let (left, right) = if scale > 0. {
                (left, right)
            } else {
                (right, left)
            };
            for (view, side) in [(left, -1.), (right, 1.)] {
                let front = view.plane(1.);
                let back = view.plane(-1.);
                assert_eq!((front.kx, front.ky, back.kx, back.ky), (0., 0., 0., 0.));
                assert!(front.ty > back.ty);
                assert!((front.tx - back.tx) * side > 0.);
                assert_eq!(front.tx, -back.tx);
            }
        }
    }
}
