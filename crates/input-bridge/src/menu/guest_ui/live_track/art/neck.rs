//! In the original scene the outside rails and four inner dividers
//! share one mesh. Project just the two boundaries of the translated neck.
use super::{Point, Track, project, tint};
use resvg::tiny_skia::{FillRule, PathBuilder, Pixmap, Transform};

pub(super) fn draw(canvas: &mut Pixmap, track: &Track, offset: Point) {
    for (rails, [near, far]) in track.extension.rails.iter().zip(track.rails) {
        continuation(canvas, rails, offset, 0.054, [255, 249, 192]);
        let [x, y] = project(near.point, offset);
        let [u, v] = project(far.point, offset);
        let width = near.width * 1920. * 0.054;
        let tip = far.width * 1920. * 0.054;
        let mut outline = PathBuilder::new();
        outline.move_to(x - width, y);
        outline.line_to(u - tip, v);
        outline.line_to(u + tip, v);
        outline.line_to(x + width, y);
        outline.close();
        if let Some(path) = outline.finish() {
            let stops = [
                (0., [242, 236, 177, 250]),
                (0.065, [190, 179, 127, 198]),
                (0.19, [255, 250, 201, 245]),
                (0.55, [234, 224, 164, 236]),
                (0.84, [158, 149, 110, 135]),
                (1., [121, 101, 78, 0]),
            ];
            let shade = tint([x, y], [u, v], &stops);
            canvas.fill_path(
                &path,
                &shade,
                FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
    }
    for string in &track.extension.strings {
        continuation(canvas, string, offset, 0.0125, [235, 235, 218]);
    }
}

fn continuation(
    canvas: &mut Pixmap,
    sections: &[Option<super::super::neck::Segment>; 2],
    offset: Point,
    thickness: f32,
    [r, g, b]: [u8; 3],
) {
    for (index, section) in sections.iter().enumerate() {
        let Some(section) = section else { continue };
        let [x, y] = project(section.start.point, offset);
        let [u, v] = project(section.end.point, offset);
        let start = section.start.width * thickness * 1920.;
        let end = section.end.width * thickness * 1920.;
        let mut outline = PathBuilder::new();
        outline.move_to(x - start, y);
        outline.line_to(x + start, y);
        outline.line_to(u + end, v);
        outline.line_to(u - end, v);
        outline.close();
        if let Some(path) = outline.finish() {
            let (from, to) = if index == 0 {
                ([x, y], [u, v])
            } else {
                ([u, v], [x, y])
            };
            let shade = tint(
                from,
                to,
                &[
                    (0., [r, g, b, 248]),
                    (0.75, [r, g, b, 222]),
                    (1., [r, g, b, 0]),
                ],
            );
            canvas.fill_path(
                &path,
                &shade,
                FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
    }
}
