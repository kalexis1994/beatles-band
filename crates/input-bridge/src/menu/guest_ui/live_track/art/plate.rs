//! Project each saddle onto the curved bridge. Its depth comes
//! from the track camera, independently of the pick's viewing angle.
mod hardware;
use super::super::Part;
use super::{Point, Track, gray, project, stroke, tint};
use resvg::tiny_skia::{FillRule, Paint, Path, PathBuilder, Pixmap, Transform};

/// Interpolate through samples at -1, 0 and 1. The center is a point on
/// the surface, not the control point of a Bezier curve.
fn arc([left, center, right]: [Point; 3], t: f32) -> Point {
    std::array::from_fn(|i| {
        center[i] + 0.5 * t * ((right[i] - left[i]) + t * (left[i] + right[i] - 2. * center[i]))
    })
}

pub(super) struct Surface(pub(super) [[Point; 3]; 3]);

impl Surface {
    pub(super) fn point(&self, across: f32, depth: f32) -> Point {
        arc(self.0.map(|row| arc(row, across / 1.5)), depth)
    }

    fn saddle(&self, lane: f32, width: f32, depth: f32) -> Option<Path> {
        let mut path = PathBuilder::new();
        let radius = 0.039;
        for side in [-1., 1.] {
            let y = side * depth;
            let start = lane + side * (width - radius);
            let end = lane - side * (width - radius);
            let [x0, y0] = self.point(start, y);
            let [x1, y1] = self.point(end, y);
            let [cx, cy] = self.point(lane, y);
            if side < 0. {
                path.move_to(x0, y0);
            } else {
                let [x, y] = self.point(lane + side * width, y);
                path.quad_to(x, y, x0, y0);
            }
            path.quad_to(2. * cx - (x0 + x1) * 0.5, 2. * cy - (y0 + y1) * 0.5, x1, y1);
            let edge = lane - side * width;
            let [corner_x, corner_y] = self.point(edge, y);
            let [u, v] = self.point(edge, y * 0.65);
            path.quad_to(corner_x, corner_y, u, v);
            let [u, v] = self.point(edge, -y * 0.65);
            path.line_to(u, v);
        }
        let [x, y] = self.point(lane - width, -depth);
        let [u, v] = self.point(lane - width + radius, -depth);
        path.quad_to(x, y, u, v);
        path.close();
        path.finish()
    }
}

pub(super) fn draw(canvas: &mut Pixmap, track: &Track, offset: Point) -> Surface {
    let surface = Surface(
        track
            .plate
            .edges
            .map(|edge| edge.map(|point| project(point, offset))),
    );
    hardware::draw(canvas, &surface, track.targets[1].width * 1920., track.part);
    surface
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::menu::guest_ui::live_track::bridge::{Plate, deck_height};

    #[test]
    fn switching_parts_changes_the_finish_but_keeps_three_contacts_on_the_same_arc() {
        let plate = Plate::project(|x, depth, height| {
            Some([180. + 100. * x, 70. - 100. * (height + 0.25 * depth)])
        })
        .unwrap();
        let surface = Surface(plate.edges);
        let draw = |part| {
            let mut image = Pixmap::new(360, 120).unwrap();
            hardware::draw(&mut image, &surface, 100., part);
            image
        };
        let guitar = draw(Part::Guitar);
        let bass = draw(Part::Bass);
        assert_ne!(guitar.data(), bass.data());
        for lane in [-1., 0., 1.] {
            let [x, y] = surface.point(lane, 0.);
            for image in [&guitar, &bass] {
                assert_eq!(image.pixel(x as u32, y as u32).unwrap().alpha(), 255);
            }
        }
    }

    #[test]
    fn a_shallower_view_flattens_the_saddles_without_moving_the_strike() {
        for scale in [100., 220.] {
            let surface = |pitch: f32| {
                let plate = Plate::project(|x, depth, height| {
                    let width = scale / (1. + depth * 0.09);
                    Some([600. + width * x, 800. - width * (height + depth * pitch)])
                })
                .unwrap();
                Surface(plate.edges)
            };
            let shallow = surface(0.20);
            let steep = surface(0.45);
            for lane in [-1., 0., 1.] {
                let strike = shallow.point(lane, 0.);
                assert_eq!(strike, steep.point(lane, 0.));
                assert!((strike[1] - (800. - scale * deck_height(lane))).abs() < 0.001);
                let bounds = |surface: &Surface| surface.saddle(lane, 0.498, 1.).unwrap().bounds();
                let face = bounds(&shallow);
                assert!(face.height() < bounds(&steep).height());
                assert!(face.top() < strike[1] && strike[1] < face.bottom());
                assert!(face.bottom() + scale * 0.058 < 800. + 0.16 * scale);
            }
        }
        assert!(Plate::project(|_, _, _| None).is_none());
    }
}
