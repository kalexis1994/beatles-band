//! A camera-facing pick has a constant downward viewing angle on every
//! string. Project the center and string spacing, then extrude the face
//! in that local frame. Distance changes size without changing pitch.
mod bridge;
mod hits;
mod neck;
mod pick;
mod plate;
use super::{Mark, Ornament, Point, Track};
use pick::Pick;
use resvg::tiny_skia::{
    Color, FillRule, GradientStop, LinearGradient, Paint, Path, PathBuilder, Pixmap,
    Point as Pixel, SpreadMode, Stroke, Transform,
};

fn gray(level: u8, opacity: u8) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color_rgba8(level, level, level, opacity);
    paint
}
fn gradient(start: Pixel, end: Pixel, stops: &[(f32, u8, u8)]) -> Paint<'static> {
    let mut paint = gray(200, 255);
    if let Some(shader) = LinearGradient::new(
        start,
        end,
        stops
            .iter()
            .map(|&(offset, c, a)| GradientStop::new(offset, Color::from_rgba8(c, c, c, a)))
            .collect(),
        SpreadMode::Pad,
        Transform::identity(),
    ) {
        paint.shader = shader;
    }
    paint
}

fn tint(start: Point, end: Point, stops: &[(f32, [u8; 4])]) -> Paint<'static> {
    let mut paint = gray(255, 80);
    if let Some(shader) = LinearGradient::new(
        Pixel::from_xy(start[0], start[1]),
        Pixel::from_xy(end[0], end[1]),
        stops
            .iter()
            .map(|&(offset, [r, g, b, a])| GradientStop::new(offset, Color::from_rgba8(r, g, b, a)))
            .collect(),
        SpreadMode::Pad,
        Transform::identity(),
    ) {
        paint.shader = shader;
    }
    paint
}

fn stroke(canvas: &mut Pixmap, path: &Path, transform: Transform, width: f32, paint: &Paint<'_>) {
    canvas.stroke_path(
        path,
        paint,
        &Stroke {
            width,
            ..Default::default()
        },
        transform,
        None,
    );
}

fn string(canvas: &mut Pixmap, [x, y]: Point, [u, v]: Point, width: f32) {
    let mut path = PathBuilder::new();
    path.move_to(x - width, y);
    path.line_to(u - width * 0.38, v);
    path.line_to(u + width * 0.38, v);
    path.line_to(x + width, y);
    path.close();
    let Some(path) = path.finish() else { return };
    let shader = gradient(
        Pixel::from_xy(x, y),
        Pixel::from_xy(u, v),
        &[(0., 235, 228), (0.62, 255, 130), (1., 205, 0)],
    );
    canvas.fill_path(
        &path,
        &shader,
        FillRule::Winding,
        Transform::identity(),
        None,
    );
}

fn project([x, y]: Point, offset: Point) -> Point {
    [1920. * x - offset[0], 1080. * y - offset[1]]
}

pub(crate) fn draw(canvas: &mut Pixmap, tracks: &[Track], offset: Point) {
    for track in tracks {
        neck::draw(canvas, track, offset);
        for [near, far] in track.lines {
            string(
                canvas,
                project(near, offset),
                project(far, offset),
                track.targets[1].width * 24.,
            );
        }
        let surface = plate::draw(canvas, track, offset);
        for note in track.notes.iter().rev() {
            let head = Pick::new(note.head, note.position, offset);
            if let Some(tail) = note.tail {
                let far = Pick::new(tail, note.position, offset);
                let mut p = PathBuilder::new();
                p.move_to(head.x, head.y);
                p.line_to(far.x, far.y);
                if let Some(line) = p.finish() {
                    stroke(
                        canvas,
                        &line,
                        Transform::identity(),
                        head.radius * 0.38,
                        &gray(245, 237),
                    );
                    stroke(
                        canvas,
                        &line,
                        Transform::identity(),
                        head.radius * 0.24,
                        &gray(if note.position.row == 0 { 15 } else { 184 }, 255),
                    );
                }
            }
        }
        // Sustains must never paint over another note in the same lane.
        for note in track.notes.iter().rev() {
            Pick::new(note.head, note.position, offset).draw(canvas, note.ornament, 1.);
        }
        // Held frets sit between the player and the approaching notes.
        bridge::indicators(canvas, track, &surface, offset);
        hits::draw(canvas, &surface, track.hit_progress);
    }
}
