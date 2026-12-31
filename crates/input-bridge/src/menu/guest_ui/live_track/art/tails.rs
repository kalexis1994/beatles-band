//! The thin guide opens into two bright strands while the native tail
//! is held. Work in units of the projected pick radius at each endpoint.
use super::super::Note;
use super::{
    FillRule, Mark, PathBuilder, Phase, Pick, Pixmap, Point, Transform, hits::light, stroke,
};

pub(super) fn draw(
    canvas: &mut Pixmap,
    note: &Note,
    end: Mark,
    offset: Point,
    seconds: f32,
    deploying: bool,
) {
    let near = Pick::new(note.head, note.fret, offset);
    let far = Pick::new(end, note.fret, offset);
    let holding = note.phase == Phase::Holding;
    let energized = note.ornament.star || deploying;
    let accent = if energized {
        [255, 211, 63]
    } else {
        [159, 164, 255]
    };
    let guide = |canvas: &mut Pixmap, width: f32, color: [u8; 3], opacity: f32| {
        let mut path = PathBuilder::new();
        path.move_to(near.x - width * near.radius, near.y);
        path.line_to(far.x - width * far.radius, far.y);
        path.line_to(far.x + width * far.radius, far.y);
        path.line_to(near.x + width * near.radius, near.y);
        path.close();
        if let Some(path) = path.finish() {
            canvas.fill_path(
                &path,
                &light(color, opacity),
                FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
    };
    if matches!(note.phase, Phase::Missed | Phase::Released) {
        guide(canvas, 0.085, [167, 166, 160], 0.42);
        return;
    }
    if !holding {
        guide(canvas, 0.23, accent, 0.28);
        guide(canvas, 0.14, accent, 0.84);
        guide(canvas, 0.065, [255, 255, 240], 0.94);
        return;
    }

    guide(canvas, 0.33, accent, 0.24);
    let wave = (seconds * 14.).sin();
    for side in [-1., 1.] {
        let mut path = PathBuilder::new();
        let center_x = (near.x + far.x) * 0.5 + side * near.radius * (0.29 + 0.09 * wave);
        let center_y = (near.y + far.y) * 0.5;
        path.move_to(near.x + side * 0.046 * near.radius, near.y);
        path.quad_to(center_x, center_y, far.x + side * 0.05 * far.radius, far.y);
        if let Some(strand) = path.finish() {
            for (width, color, alpha) in [(0.245, accent, 0.5), (0.137, [255, 255, 244], 1.)] {
                stroke(
                    canvas,
                    &strand,
                    Transform::identity(),
                    width * near.radius,
                    &light(color, alpha),
                );
            }
        }
    }
    sparks(canvas, &near, seconds, energized);
}

fn sparks(canvas: &mut Pixmap, near: &Pick, seconds: f32, energized: bool) {
    let unit = near.radius;
    let colors = [
        [249, 78, 133],
        [255, 216, 43],
        [255, 126, 54],
        [202, 240, 61],
    ];
    for i in 0..9 {
        let age = (seconds * 1.66 + i as f32 / 9.).rem_euclid(1.);
        let x = near.x + unit * (0.55 + age * 1.4) * (i as f32 * 2.4).sin();
        let y = near.y - unit * (0.65 + 3.15 * age);
        let color = if energized && i % 2 == 0 {
            [255, 248, 160]
        } else {
            colors[i % 4]
        };
        for size in [0.48, 1.] {
            if let Some(ring) = PathBuilder::from_circle(x, y, unit * size * (0.06 + age * 0.26)) {
                stroke(
                    canvas,
                    &ring,
                    Transform::identity(),
                    0.042 * unit,
                    &light(color, (1. - age) * 1.4),
                );
            }
        }
    }
    for (size, alpha) in [(0.48, 0.18), (0.32, 0.39), (0.16, 0.96)] {
        if let Some(glow) = PathBuilder::from_circle(near.x, near.y, unit * size) {
            canvas.fill_path(
                &glow,
                &light([255, 250, 183], alpha),
                FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
    }
}
