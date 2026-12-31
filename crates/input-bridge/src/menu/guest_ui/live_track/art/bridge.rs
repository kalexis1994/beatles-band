//! The fixed bridge has no fret icons. The raised glass belongs to the
//! held buttons, so a release leaves no ghost even during a sustain.
use super::super::bridge::{BLOCK_HALF_DEPTH, BLOCK_HALF_WIDTH, Plate};
use super::plate::Surface;
use super::{Ornament, Pick, Point, Track, View, gray, project, stroke, tint};
use resvg::tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Transform};

fn facet(canvas: &mut Pixmap, points: [Point; 4], paint: &Paint<'_>, rim: f32) {
    let [first, rest @ ..] = points;
    let mut path = PathBuilder::new();
    path.move_to(first[0], first[1]);
    for [x, y] in rest {
        path.line_to(x, y);
    }
    finish(canvas, path, paint, rim);
}

fn finish(canvas: &mut Pixmap, mut path: PathBuilder, paint: &Paint<'_>, rim: f32) {
    path.close();
    if let Some(path) = path.finish() {
        canvas.fill_path(&path, paint, FillRule::Winding, Transform::identity(), None);
        stroke(canvas, &path, Transform::identity(), rim, &gray(255, 148));
    }
}

// Both vertical faces meet the saddle at a curved edge. The same
// Bezier is reused in reverse to close the floor without a seam.
#[derive(Clone, Copy)]
struct ContactEdge {
    left: Point,
    control: Point,
    right: Point,
}

impl ContactEdge {
    fn on(surface: &Surface, lane: usize, depth: f32) -> Self {
        let across = lane as f32 - 1.;
        let t = depth / Plate::HALF_DEPTH;
        let left = surface.point(across - BLOCK_HALF_WIDTH, t);
        let right = surface.point(across + BLOCK_HALF_WIDTH, t);
        let middle = surface.point(across, t);
        let control = std::array::from_fn(|i| 2. * middle[i] - 0.5 * (left[i] + right[i]));
        Self {
            left,
            control,
            right,
        }
    }

    fn curve_to(self, path: &mut PathBuilder, end: Point) {
        path.quad_to(self.control[0], self.control[1], end[0], end[1]);
    }

    fn face(self, canvas: &mut Pixmap, [left, right]: [Point; 2], paint: &Paint<'_>, rim: f32) {
        let mut path = PathBuilder::new();
        path.move_to(left[0], left[1]);
        path.line_to(right[0], right[1]);
        path.line_to(self.right[0], self.right[1]);
        self.curve_to(&mut path, self.left);
        finish(canvas, path, paint, rim);
    }
}

pub(super) fn indicators(
    canvas: &mut Pixmap,
    track: &Track,
    surface: &Surface,
    offset: Point,
    views: [View; 3],
) {
    for (lane, block) in track.blocks.iter().enumerate() {
        let Some(block) = block else { continue };
        let front = ContactEdge::on(surface, lane, BLOCK_HALF_DEPTH);
        let back = ContactEdge::on(surface, lane, -BLOCK_HALF_DEPTH);
        let [a, b] = block.front_top.map(|point| project(point, offset));
        let [e, f] = block.back_top.map(|point| project(point, offset));
        let [c, d] = [front.right, front.left];
        let [g, h] = [back.right, back.left];
        let width = (a[0] - b[0]).abs();
        let rim = width * 0.012;
        let frost = tint(
            e,
            h,
            &[
                (0., [212, 248, 255, 94]),
                (0.48, [156, 220, 235, 38]),
                (1., [239, 255, 255, 191]),
            ],
        );
        back.face(canvas, [e, f], &frost, rim);
        let mut floor = PathBuilder::new();
        floor.move_to(h[0], h[1]);
        back.curve_to(&mut floor, g);
        floor.line_to(c[0], c[1]);
        front.curve_to(&mut floor, d);
        finish(canvas, floor, &gray(255, 216), rim);
        Pick::new(block.mark, block.fret, offset).draw(
            canvas,
            views[lane],
            Ornament::default(),
            0.85,
        );
        let sides = tint(
            a,
            d,
            &[
                (0., [255, 255, 255, 152]),
                (0.43, [194, 240, 252, 36]),
                (1., [208, 247, 255, 184]),
            ],
        );
        facet(canvas, [a, e, h, d], &sides, rim);
        facet(canvas, [b, f, g, c], &sides, rim);
        facet(canvas, [e, f, b, a], &gray(255, 154), rim);
        let sheen = tint(
            a,
            d,
            &[
                (0., [255, 255, 255, 110]),
                (0.10, [231, 249, 255, 48]),
                (0.56, [215, 243, 255, 46]),
                (0.86, [233, 251, 255, 115]),
                (1., [250, 255, 255, 217]),
            ],
        );
        front.face(canvas, [a, b], &sheen, rim);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glass_floor_follows_the_plate_on_both_edges_and_in_mirrored_play() {
        for spacing in [104_f32, 212., -212.] {
            let plate = Plate::project(|x, depth, height| {
                let scale = spacing.abs() / (1. + depth * 0.13);
                Some([
                    730. + x * scale * spacing.signum(),
                    810. - scale * (height + depth * 0.24),
                ])
            })
            .unwrap();
            let surface = Surface(plate.edges);
            for lane in 0..3 {
                for depth in [-BLOCK_HALF_DEPTH, BLOCK_HALF_DEPTH] {
                    let edge = ContactEdge::on(&surface, lane, depth);
                    for t in [0., 0.25, 0.5, 0.75, 1.] {
                        let expected = surface.point(
                            lane as f32 - 1. + (2. * t - 1.) * BLOCK_HALF_WIDTH,
                            depth / Plate::HALF_DEPTH,
                        );
                        for (axis, target) in expected.into_iter().enumerate() {
                            let actual = (1. - t) * (1. - t) * edge.left[axis]
                                + 2. * t * (1. - t) * edge.control[axis]
                                + t * t * edge.right[axis];
                            assert!((target - actual).abs() < 0.001);
                        }
                    }
                    if lane != 1 {
                        assert!((edge.left[1] - edge.right[1]).abs() > 1.);
                    }
                }
            }
        }
    }
}
