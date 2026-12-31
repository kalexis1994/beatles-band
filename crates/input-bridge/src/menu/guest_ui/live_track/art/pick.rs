//! A rounded triangular profile lit in camera space. Cache both orientations
//! at high resolution so each frame only needs a filtered sprite and any
//! chart-specific markings. Sizes remain proportional to projected lane width.
use super::{Mark, Ornament, Point, gray, project, stroke};
use instrument_layout::Position;
use resvg::tiny_skia::{FillRule, FilterQuality, PathBuilder, Pixmap, PixmapPaint, Transform};
use std::sync::OnceLock;

const RADIUS: f32 = 76.;
const SIDE: u32 = 200;
const PITCH: f32 = 23_f32.to_radians();
fn half_depth() -> f32 {
    0.30 * PITCH.sin()
}

pub(super) struct Pick {
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    upper: bool,
}

impl Pick {
    pub fn new(mark: Mark, position: Position, offset: Point) -> Self {
        let [x, y] = project(mark.point, offset);
        Self {
            x,
            y,
            radius: mark.width * 1920. * 0.193,
            upper: position.row == 0,
        }
    }

    fn face_center(&self, front: bool) -> f32 {
        self.y + self.radius * if front { half_depth() } else { -half_depth() }
    }

    pub fn draw(&self, canvas: &mut Pixmap, ornament: Ornament, opacity: f32) {
        static UPPER: OnceLock<Option<Pixmap>> = OnceLock::new();
        static LOWER: OnceLock<Option<Pixmap>> = OnceLock::new();
        let cache = if self.upper { &UPPER } else { &LOWER };
        let Some(image) = cache.get_or_init(|| render(self.upper)) else {
            return;
        };
        let scale = self.radius / RADIUS;
        let half = SIDE as f32 * 0.5 * scale;
        let transform = Transform::from_row(scale, 0., 0., scale, self.x - half, self.y - half);
        let paint = PixmapPaint {
            opacity,
            quality: FilterQuality::Bicubic,
            ..Default::default()
        };
        canvas.draw_pixmap(0, 0, image.as_ref(), &paint, transform, None);
        if !ornament.hopo && !ornament.star {
            return;
        }
        let direction = if self.upper { -1. } else { 1. };
        let face = Transform::from_row(
            self.radius,
            0.,
            0.,
            direction * self.radius * PITCH.cos(),
            self.x,
            self.face_center(true),
        );
        let accent = gray(if self.upper { 252 } else { 12 }, 255);
        if ornament.star {
            let mut p = PathBuilder::new();
            p.move_to(0., -0.45);
            p.cubic_to(0.62, -0.45, 0.51, -0.07, 0.14, 0.36);
            p.quad_to(0., 0.55, -0.14, 0.36);
            p.cubic_to(-0.51, -0.07, -0.62, -0.45, 0., -0.45);
            p.close();
            if let Some(path) = p.finish() {
                stroke(canvas, &path, face, 0.068, &accent);
            }
        }
        if ornament.hopo
            && let Some(dot) = PathBuilder::from_circle(0., -0.10, 0.21)
        {
            canvas.fill_path(&dot, &accent, FillRule::Winding, face, None);
        }
    }
}

// Blend the three arcs at the shoulders and tip. The continuous derivative
// keeps the specular highlight smooth through each corner.
fn rounded_join(a: f32, b: f32) -> f32 {
    const BLEND: f32 = 0.56;
    let overlap = (BLEND - (a - b).abs()).max(0.);
    a.max(b) + overlap * overlap / (4. * BLEND)
}

fn distance(x: f32, y: f32) -> f32 {
    let arc = |x: f32, y: f32| (x * x + y * y).sqrt();
    let shoulders = rounded_join(arc(x - 1.05, y + 0.40), arc(x + 1.05, y + 0.40)) - 1.94;
    rounded_join(shoulders, arc(x, y - 1.37) - 2.27)
}

fn smooth(value: f32) -> f32 {
    let t = value.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Sample the rim, recessed gasket and enamel from the same profile.
/// Only the shape flips. The key light always comes from the upper left.
fn finish(x: f32, y: f32, sign: f32, inside: f32) -> f32 {
    let light = if inside < 0.33 {
        let dx = distance(x + 0.01, y) - distance(x - 0.01, y);
        let dy = (distance(x, y + 0.01) - distance(x, y - 0.01)) * sign;
        (-0.44 * dx - 0.90 * dy) / (dx * dx + dy * dy).sqrt().max(0.0001)
    } else {
        0.
    };
    let rim = mix(142. + 78. * light, 248., smooth(inside / 0.075));
    let rim = mix(rim, 169. - 58. * light, smooth((inside - 0.095) / 0.072));
    let gasket = mix(9., 32. - 13. * light, smooth((inside - 0.165) / 0.07));
    let edge = mix(rim, gasket, smooth((inside - 0.148) / 0.035));
    let shine = smooth((0.50 - ((y * sign + 0.34) + x * 0.23).abs()) / 0.48);
    let enamel = if sign < 0. {
        11. + shine * 21. + x * x * 11.
    } else {
        241. + shine * 10. - y * sign * 6. - x * x * 11.
    };
    let center = mix(
        enamel * 0.67 - 17. * light,
        enamel,
        smooth((inside - 0.24) / 0.11),
    );
    mix(edge, center, smooth((inside - 0.233) / 0.03))
}

fn render(upper: bool) -> Option<Pixmap> {
    let mut image = Pixmap::new(SIDE, SIDE)?;
    let sign = if upper { -1. } else { 1. };
    let local = |pixel: u32| (pixel as f32 + 0.5 - SIDE as f32 / 2.) / RADIUS;
    for (index, pixel) in image.data_mut().chunks_exact_mut(4).enumerate() {
        let x = local(index as u32 % SIDE);
        let y = local(index as u32 / SIDE);
        let profile = |dy| sign * dy / PITCH.cos();
        let front_y = profile(y - half_depth());
        let depth = -distance(x, front_y);
        let surface = distance(x, profile(y - y.clamp(-half_depth(), half_depth())));
        let shadow = distance(x - 0.045, profile(y - half_depth() - 0.13));
        let coverage = smooth(0.5 - surface / 0.044);
        let alpha = coverage + (1. - coverage) * 0.56 * smooth((0.17 - shadow) / 0.32);
        let wall = 208. + 42. * (x * 6. + 0.8).cos() - x * x * 74.;
        let shade = mix(
            wall,
            finish(x, front_y, sign, depth),
            smooth(0.5 + depth / 0.032),
        );
        let gray = (shade.clamp(0., 255.) * coverage).round() as u8;
        pixel.copy_from_slice(&[gray, gray, gray, (255. * alpha).round() as u8]);
    }
    Some(image)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_rows_show_the_upper_edge_at_every_distance() {
        for row in 0..2 {
            let sample = |lane, width| {
                let pick = Pick::new(
                    Mark {
                        point: [0.3 + lane as f32 * 0.2, 0.4],
                        width,
                    },
                    Position { lane, row },
                    [0., 0.],
                );
                let front = pick.face_center(true);
                let back = pick.face_center(false);
                assert!(back < pick.y && pick.y < front);
                assert_eq!(pick.upper, row == 0);
                (pick.radius, (front - back) / pick.radius)
            };
            let far = sample(0, 0.04);
            let near = sample(2, 0.12);
            assert!(near.0 > far.0);
            assert!((near.1 - far.1).abs() < 1e-5);
        }
    }

    #[test]
    fn cached_picks_are_monochrome_and_premultiplied() {
        for upper in [true, false] {
            let image = render(upper).unwrap();
            for pixel in image.data().chunks_exact(4) {
                assert_eq!(pixel[0], pixel[1]);
                assert_eq!(pixel[1], pixel[2]);
                assert!(pixel[2] <= pixel[3]);
            }
        }
    }
}
