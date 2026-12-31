//! The string projection controls the lateral angle of the incoming pick
//! and its held counterpart. Both keep the same downward pitch.
mod beatlemania;
mod bridge;
mod hits;
mod neck;
mod pick;
mod plate;
mod tails;
use super::{Mark, Ornament, Phase, Point, Track};
use pick::{Pick, View};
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
        let views = View::for_strings(track.lines);
        neck::draw(canvas, track, offset);
        for [near, far] in track.lines {
            string(
                canvas,
                project(near, offset),
                project(far, offset),
                track.targets[1].width * 24.,
            );
        }
        if track.deploying {
            beatlemania::light_strings(canvas, track, offset);
        }
        let surface = plate::draw(canvas, track, offset);
        for note in track.notes.iter().rev() {
            if let Some(tail) = note.tail {
                tails::draw(
                    canvas,
                    note,
                    tail,
                    offset,
                    track.song_seconds,
                    track.deploying,
                );
            }
        }
        // Sustains must never paint over another note in the same lane.
        for note in track.notes.iter().rev() {
            if matches!(note.phase, Phase::Approaching | Phase::Missed) {
                let pick = Pick::new(note.head, note.fret, offset);
                pick.draw(canvas, views[note.lane], note.ornament, 1.);
            }
        }
        // Held frets sit between the player and the approaching notes.
        bridge::indicators(canvas, track, &surface, offset, views);
        hits::draw(canvas, &surface, track.hit_progress, track.phrase_hits);
    }
}
