//! The game still owns the floral neck, band meter and multiplier.
//! Relight only the replacement strings and the two rows of picks.
use super::{FillRule, PathBuilder, Pixmap, Point, Track, Transform, project, tint};

pub(super) fn light_strings(canvas: &mut Pixmap, track: &Track, offset: Point) {
    let pulse = 0.85 + 0.15 * (track.song_seconds * 6.).sin();
    for (lane, [start, end]) in track.lines.iter().copied().enumerate() {
        let near = project(start, offset);
        let far = project(end, offset);
        let unit = track.targets[lane].width * 1920.;
        let tip = track.rails[0][1].width * 1920.;
        for (width, rgb, alpha) in [
            (0.070, [255, 137, 12], 42.),
            (0.042, [255, 201, 26], 200.),
            (0.029, [203, 90, 15], 230.),
            (0.017, [255, 255, 183], 255.),
        ] {
            let mut path = PathBuilder::new();
            path.move_to(near[0] - width * unit, near[1]);
            path.line_to(far[0] - width * tip, far[1]);
            path.line_to(far[0] + width * tip, far[1]);
            path.line_to(near[0] + width * unit, near[1]);
            path.close();
            if let Some(ribbon) = path.finish() {
                let [r, g, b] = rgb;
                let a = (alpha * pulse) as u8;
                let paint = tint(
                    near,
                    far,
                    &[(0., [r, g, b, a]), (0.58, [r, g, b, a]), (1., [r, g, b, 0])],
                );
                canvas.fill_path(
                    &ribbon,
                    &paint,
                    FillRule::Winding,
                    Transform::identity(),
                    None,
                );
            }
        }
    }
}
