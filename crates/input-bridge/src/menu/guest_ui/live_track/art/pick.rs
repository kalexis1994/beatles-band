//! Light the two picks and the split barre in camera space. Cache each shape
//! at high resolution so each frame only needs a filtered sprite and any
//! chart-specific markings. Sizes remain proportional to projected lane width.
mod view;
use super::super::Fret;
use super::{Mark, Ornament, Point, gray, project, stroke};
use resvg::tiny_skia::{FillRule, FilterQuality, PathBuilder, Pixmap, PixmapPaint, Transform};
use std::sync::OnceLock;
pub(super) use view::View;

const RADIUS: f32 = 76.;
const SIDE: u32 = 200;
pub(super) struct Pick {
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    fret: Fret,
}

impl Pick {
    pub fn new(mark: Mark, fret: Fret, offset: Point) -> Self {
        let [x, y] = project(mark.point, offset);
        Self {
            x,
            y,
            radius: mark.width * 1920. * 0.193,
            fret,
        }
    }

    pub fn draw(&self, canvas: &mut Pixmap, view: View, ornament: Ornament, opacity: f32) {
        type Finishes = [OnceLock<Option<Pixmap>>; 2];
        static IMAGES: [[Finishes; 3]; 3] =
            [const { [const { [const { OnceLock::new() }; 2] }; 3] }; 3];
        let variant = match self.fret {
            Fret::Upper => 0,
            Fret::Lower => 1,
            Fret::Barre => 2,
        };
        let cache = &IMAGES[view as usize][variant][usize::from(ornament.star)];
        let Some(image) = cache.get_or_init(|| render(self.fret, ornament.star, view)) else {
            return;
        };
        let basis = Transform::from_translate(self.x, self.y).pre_scale(self.radius, self.radius);
        let half = SIDE as f32 * 0.5;
        let transform = basis
            .pre_scale(RADIUS.recip(), RADIUS.recip())
            .pre_translate(-half, -half);
        let paint = PixmapPaint {
            opacity,
            quality: FilterQuality::Bicubic,
            ..Default::default()
        };
        canvas.draw_pixmap(0, 0, image.as_ref(), &paint, transform, None);
        if !ornament.hopo && !ornament.star {
            return;
        }
        let direction = if self.fret == Fret::Upper { -1. } else { 1. };
        let face = basis.pre_concat(view.plane(1.)).pre_scale(1., direction);
        let accent = gray(if self.fret != Fret::Lower { 252 } else { 12 }, 255);
        if ornament.star && self.fret != Fret::Barre {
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
            && let Some(dot) = PathBuilder::from_circle(
                0.,
                if self.fret == Fret::Barre {
                    -0.32
                } else {
                    -0.10
                },
                0.21,
            )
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

fn distance(fret: Fret, x: f32, y: f32) -> f32 {
    if fret == Fret::Barre {
        let dx = x.abs() - 0.38;
        let dy = y.abs() - 0.39;
        return dx.max(0.).hypot(dy.max(0.)) + dx.max(dy).min(0.) - 0.56;
    }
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
fn finish(fret: Fret, x: f32, y: f32, sign: f32, inside: f32) -> f32 {
    let light = if inside < 0.33 {
        let dx = distance(fret, x + 0.01, y) - distance(fret, x - 0.01, y);
        let dy = (distance(fret, x, y + 0.01) - distance(fret, x, y - 0.01)) * sign;
        (-0.44 * dx - 0.90 * dy) / (dx * dx + dy * dy).sqrt().max(0.0001)
    } else {
        0.
    };
    let rim = mix(142. + 78. * light, 248., smooth(inside / 0.075));
    let rim = mix(rim, 169. - 58. * light, smooth((inside - 0.095) / 0.072));
    let gasket = mix(9., 32. - 13. * light, smooth((inside - 0.165) / 0.07));
    let edge = mix(rim, gasket, smooth((inside - 0.148) / 0.035));
    let shine = smooth((0.50 - ((y * sign + 0.34) + x * 0.23).abs()) / 0.48);
    let dark = 11. + shine * 21. + x * x * 11.;
    let ivory = 241. + shine * 10. - y * sign * 6. - x * x * 11.;
    let enamel = match fret {
        Fret::Upper => dark,
        Fret::Lower => ivory,
        // Filter the sloping seam across two texels in the cached sprite.
        Fret::Barre => mix(dark, ivory, smooth(0.5 + y * RADIUS * 0.5)),
    };
    let center = mix(
        enamel * 0.67 - 17. * light,
        enamel,
        smooth((inside - 0.24) / 0.11),
    );
    mix(edge, center, smooth((inside - 0.233) / 0.03))
}

fn render(fret: Fret, phrase: bool, profile: View) -> Option<Pixmap> {
    let mut image = Pixmap::new(SIDE, SIDE)?;
    let sign = if fret == Fret::Upper { -1. } else { 1. };
    let front = profile.plane(1.).invert()?;
    let middle = profile.plane(0.).invert()?;
    let back = profile.plane(-1.).invert()?;
    let local = |pixel: u32| (pixel as f32 + 0.5 - SIDE as f32 / 2.) / RADIUS;
    for (index, pixel) in image.data_mut().chunks_exact_mut(4).enumerate() {
        let x = local(index as u32 % SIDE);
        let y = local(index as u32 / SIDE);
        // Invert the same projected plane used for the face markings.
        // Sweep the solid through its depth so the far side of the rim
        // remains visible from above and from either side.
        let sample = |plane: Transform, x: f32, y: f32| {
            let mut point = resvg::tiny_skia::Point::from_xy(x, y);
            plane.map_point(&mut point);
            (point.x, point.y * sign)
        };
        let (front_x, front_y) = sample(front, x, y);
        let depth = -distance(fret, front_x, front_y);
        let mut surface = -depth;
        for plane in [middle, back] {
            let (u, v) = sample(plane, x, y);
            surface = surface.min(distance(fret, u, v));
        }
        let (u, v) = sample(front, x - 0.045, y - 0.13);
        let shadow = distance(fret, u, v);
        let coverage = smooth(0.5 - surface / 0.044);
        let alpha = coverage + (1. - coverage) * 0.56 * smooth((0.17 - shadow) / 0.32);
        let wall = 208. + 42. * (x * 6. + 0.8).cos() - x * x * 74.;
        let shade = mix(
            wall,
            finish(fret, front_x, front_y, sign, depth),
            smooth(0.5 + depth / 0.032),
        );
        let gray = (shade.clamp(0., 255.) * coverage).round() as u8;
        if phrase {
            // Gold hardware and an ivory glint around the existing enamel.
            // Follow the bevel silhouette, including the two opposite tips.
            let rim = 1. - smooth((depth - 0.13) / 0.05);
            let glow = (1. - alpha) * 0.55 * smooth((0.25 - surface) / 0.25);
            let highlight = smooth((shade - 155.) / 98.);
            let gold = [255., 155. + 95. * highlight, 18. + 120. * highlight];
            let [r, g, b] = gold
                .map(|channel| (mix(gray as f32, channel * coverage, rim) + channel * glow) as u8);
            pixel.copy_from_slice(&[r, g, b, (255. * (alpha + glow)).round() as u8]);
        } else {
            pixel.copy_from_slice(&[gray, gray, gray, (255. * alpha).round() as u8]);
        }
    }
    Some(image)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_rows_show_the_upper_edge_at_every_distance() {
        for row in [Fret::Upper, Fret::Lower, Fret::Barre] {
            let sample = |lane: usize, width| {
                let pick = Pick::new(
                    Mark {
                        point: [0.3 + lane as f32 * 0.2, 0.4],
                        width,
                    },
                    row,
                    [0., 0.],
                );
                let view = View::for_strings([
                    [[0.4, 0.9], [0.5, 0.2]],
                    [[0.5, 0.9], [0.5, 0.2]],
                    [[0.6, 0.9], [0.5, 0.2]],
                ])[lane];
                let basis =
                    Transform::from_translate(pick.x, pick.y).pre_scale(pick.radius, pick.radius);
                let front = basis.pre_concat(view.plane(1.)).ty;
                let back = basis.pre_concat(view.plane(-1.)).ty;
                assert!(back < pick.y && pick.y < front);
                assert_eq!(pick.fret, row);
                (pick.radius, (front - back) / pick.radius)
            };
            let far = sample(0, 0.04);
            let near = sample(2, 0.12);
            assert!(near.0 > far.0);
            assert!((near.1 - far.1).abs() < 1e-5);
        }
    }

    #[test]
    fn phrase_gold_stays_on_the_rim_and_keeps_both_faces_readable() {
        for fret in [Fret::Upper, Fret::Lower, Fret::Barre] {
            let ordinary = render(fret, false, View::Center).unwrap();
            let phrase = render(fret, true, View::Center).unwrap();
            assert_eq!(ordinary.pixel(100, 100), phrase.pixel(100, 100));
            assert!(
                phrase
                    .data()
                    .chunks_exact(4)
                    .any(|pixel| pixel[0] > pixel[2])
            );
            for pixel in phrase.data().chunks_exact(4) {
                assert!(pixel[..3].iter().all(|channel| *channel <= pixel[3]));
            }
        }
    }

    #[test]
    fn barre_has_a_dark_upper_half_and_an_ivory_lower_half() {
        let image = render(Fret::Barre, false, View::Center).unwrap();
        assert!(image.pixel(100, 85).unwrap().red() < 55);
        assert!(image.pixel(100, 132).unwrap().red() > 200);
    }

    #[test]
    fn cached_picks_are_monochrome_and_premultiplied() {
        for fret in [Fret::Upper, Fret::Lower, Fret::Barre] {
            let image = render(fret, false, View::Center).unwrap();
            for pixel in image.data().chunks_exact(4) {
                assert_eq!(pixel[0], pixel[1]);
                assert_eq!(pixel[1], pixel[2]);
                assert!(pixel[2] <= pixel[3]);
            }
        }
    }
}
