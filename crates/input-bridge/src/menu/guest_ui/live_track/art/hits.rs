//! A flash at the saddle, expanding orbits and four-point stars. Use
//! warm light for both rows so the picks keep their monochrome identity.
use super::{FillRule, Paint, Path, PathBuilder, Pixmap, Transform, plate::Surface, stroke};

pub(super) fn light([r, g, b]: [u8; 3], opacity: f32) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color_rgba8(r, g, b, (255. * opacity.clamp(0., 1.)) as u8);
    paint
}

const GOLD: [u8; 3] = [255, 188, 44];
const CREAM: [u8; 3] = [255, 244, 145];
const WHITE: [u8; 3] = [255, 255, 241];

pub(super) fn draw(
    canvas: &mut Pixmap,
    surface: &Surface,
    progress: [Option<f32>; 3],
    phrase_hits: [bool; 3],
) {
    for (lane, elapsed) in progress.into_iter().enumerate() {
        let Some(t) = elapsed else { continue };
        let across = lane as f32 - 1.;
        let center = surface.point(across, 0.);
        let left = surface.point(across - 0.5, 0.);
        let right = surface.point(across + 0.5, 0.);
        let unit = (right[0] - left[0]).abs();
        let slope = (right[1] - left[1]) * (right[0] - left[0]).signum();
        let local = Transform::from_row(unit, slope, 0., unit, center[0], center[1]);
        orbits(canvas, local, t);
        stars(canvas, local, t, phrase_hits[lane]);
    }
}

fn orbits(canvas: &mut Pixmap, local: Transform, t: f32) {
    let flash = (1. - t * 2.5).max(0.);
    if flash > 0. {
        for (width, height, color, opacity) in [
            (0.48, 0.14, GOLD, 0.14),
            (0.41, 0.10, GOLD, 0.35),
            (0.36, 0.065, CREAM, 0.8),
            (0.32, 0.031, WHITE, 1.),
        ] {
            if let Some(halo) = oval(width, height, -0.015) {
                canvas.fill_path(
                    &halo,
                    &light(color, flash * opacity),
                    FillRule::Winding,
                    local,
                    None,
                );
            }
        }
    }
    let fade = (1. - t).powi(3);
    for (radius, rise, tilt) in [(0.27, 0.0, -0.06), (0.31, 0.1, 0.04), (0.34, 0.18, -0.1)] {
        let width = radius + 0.72 * t;
        let Some(ring) = oval(width, 0.25 * width, -rise * (0.3 + t)) else {
            continue;
        };
        let transform = local.pre_concat(Transform::from_row(1., tilt, 0., 1., 0., 0.));
        stroke(canvas, &ring, transform, 0.043, &light(GOLD, 0.35 * fade));
        stroke(canvas, &ring, transform, 0.012, &light(CREAM, 1.6 * fade));
    }
}

fn oval(width: f32, height: f32, y: f32) -> Option<Path> {
    let rect = resvg::tiny_skia::Rect::from_ltrb(-width, y - height, width, y + height)?;
    PathBuilder::from_oval(rect)
}

fn star() -> Option<Path> {
    let mut path = PathBuilder::new();
    path.move_to(0., -1.);
    path.quad_to(0.12, -0.12, 1., 0.);
    path.quad_to(0.12, 0.12, 0., 1.);
    path.quad_to(-0.12, 0.12, -1., 0.);
    path.quad_to(-0.12, -0.12, 0., -1.);
    path.close();
    path.finish()
}

fn stars(canvas: &mut Pixmap, local: Transform, t: f32, phrase: bool) {
    let (halo, edge) = if phrase {
        ([186, 234, 255], WHITE)
    } else {
        (GOLD, CREAM)
    };
    let Some(star) = star() else { return };
    // Horizontal spread, lift and size in string spacing units. Vary
    // rotation and lift deterministically, including during slow frames.
    let spray = [
        (-0.39, 0.19, 0.72),
        (-0.34, 0.52, 1.),
        (-0.21, 0.43, 0.7),
        (-0.09, 0.63, 0.87),
        (0.09, 0.49, 0.62),
        (0.28, 0.58, 1.),
        (0.39, 0.26, 0.85),
        (0.33, 0.08, 1.),
        (-0.26, -0.09, 0.75),
        (-0.08, -0.13, 0.64),
        (0.18, -0.08, 0.75),
        (0.19, 0.26, 0.55),
    ];
    let fade = ((1. - t) * 1.85).min(1.);
    for (i, (x, lift, scale)) in spray.into_iter().enumerate() {
        let radius = (0.028 + 0.115 * t) * scale;
        let (sin, cos) = (i as f32 * 2.17 + t * 0.8).sin_cos();
        let transform = local.pre_concat(Transform::from_row(
            radius * cos,
            radius * sin,
            -radius * sin,
            radius * cos,
            x * (0.66 + 0.68 * t),
            -lift * (0.45 + 1.13 * t) + t * t * 0.27,
        ));
        let core = (1. - t * 2.4).max(0.);
        stroke(canvas, &star, transform, 0.42, &light(halo, fade * 0.32));
        stroke(canvas, &star, transform, 0.17, &light(edge, fade));
        if core > 0. {
            canvas.fill_path(
                &star,
                &light(WHITE, core * 1.7),
                FillRule::Winding,
                transform,
                None,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_burst_moves_with_its_contact_and_leaves_idle_strings_clear() {
        for spacing in [90., -90.] {
            let surface = Surface([[-1.5, 0., 1.5].map(|x| [180. + x * spacing, 100.]); 3]);
            let mut image = Pixmap::new(360, 160).unwrap();
            draw(&mut image, &surface, [None; 3], [false; 3]);
            assert!(image.data().iter().all(|&b| b == 0));
            draw(&mut image, &surface, [Some(0.1), None, None], [false; 3]);
            let contact = |x| image.pixel(x, 100).unwrap().alpha();
            assert!(contact((180. - spacing) as u32) > 0);
            assert_eq!(contact(180), 0);
            assert_eq!(contact((180. + spacing) as u32), 0);
        }
    }
}
