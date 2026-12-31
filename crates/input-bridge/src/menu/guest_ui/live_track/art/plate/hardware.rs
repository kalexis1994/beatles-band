//! Instrument-specific finishes share the same projected strike surface.
//! Widths and offsets are fractions of one string spacing.
use super::{
    FillRule, Paint, Part, Path, PathBuilder, Pixmap, Surface, Transform, gray, stroke, tint,
};

pub(super) fn draw(canvas: &mut Pixmap, surface: &Surface, unit: f32, part: Part) {
    let mut hardware = Hardware {
        canvas,
        surface,
        unit,
    };
    match part {
        Part::Guitar => hardware.rickenbacker(),
        Part::Bass => hardware.hofner(),
    }
}

struct Hardware<'a> {
    canvas: &'a mut Pixmap,
    surface: &'a Surface,
    unit: f32,
}

impl Hardware<'_> {
    fn fill(&mut self, path: &Path, paint: &Paint<'_>, drop: f32) {
        self.canvas.fill_path(
            path,
            paint,
            FillRule::Winding,
            Transform::from_translate(0., drop * self.unit),
            None,
        );
    }

    fn rim(&mut self, path: &Path, width: f32, paint: &Paint<'_>) {
        stroke(
            self.canvas,
            path,
            Transform::identity(),
            width * self.unit,
            paint,
        );
    }

    fn chrome(&self) -> Paint<'static> {
        tint(
            self.surface.point(-1.5, 0.),
            self.surface.point(1.5, 0.),
            &[
                (0., [45, 47, 46, 255]),
                (0.08, [201, 204, 198, 255]),
                (0.16, [87, 94, 100, 255]),
                (0.29, [228, 230, 222, 255]),
                (0.34, [255, 250, 227, 255]),
                (0.47, [142, 153, 159, 255]),
                (0.65, [238, 241, 239, 255]),
                (0.74, [71, 78, 85, 255]),
                (0.9, [217, 221, 214, 255]),
                (1., [58, 55, 50, 255]),
            ],
        )
    }

    fn rickenbacker(&mut self) {
        let (Some(plate), Some(recess)) = (
            self.surface.saddle(0., 1.49, 1.),
            self.surface.saddle(0., 1.31, 0.78),
        ) else {
            return;
        };
        let chrome = self.chrome();
        self.fill(&plate, &gray(5, 215), 0.058);
        self.fill(&plate, &gray(48, 255), 0.036);
        self.fill(&plate, &chrome, 0.024);
        self.fill(&plate, &chrome, 0.);
        self.rim(&plate, 0.012, &gray(13, 255));
        self.fill(&recess, &gray(17, 255), 0.);
        self.rim(&recess, 0.009, &gray(255, 190));
        for lane in [-1., 0., 1.] {
            let Some(cover) = self.surface.saddle(lane, 0.304, 0.67) else {
                continue;
            };
            self.fill(&cover, &gray(74, 255), 0.012);
            self.fill(&cover, &chrome, 0.);
            self.rim(&cover, 0.007, &gray(252, 196));
            self.contact(lane, 0.256, 0.32);
            for side in [-1., 1.] {
                self.screw(lane + side * 0.39, 0.048, false);
            }
        }
    }

    fn hofner(&mut self) {
        let (Some(foot), Some(crest)) = (
            self.surface.saddle(0., 1.49, 0.94),
            self.surface.saddle(0., 1.265, 0.67),
        ) else {
            return;
        };
        let ebony = tint(
            self.surface.point(-1.5, 0.),
            self.surface.point(1.5, 0.),
            &[
                (0., [24, 16, 11, 255]),
                (0.25, [77, 51, 33, 255]),
                (0.54, [31, 22, 18, 255]),
                (0.72, [60, 41, 28, 255]),
                (1., [17, 13, 11, 255]),
            ],
        );
        self.fill(&foot, &gray(7, 237), 0.058);
        self.fill(&foot, &ebony, 0.032);
        self.rim(&foot, 0.012, &gray(6, 255));
        self.fill(&foot, &ebony, 0.);
        self.rim(
            &foot,
            0.007,
            &tint(
                self.surface.point(-1.5, 0.),
                self.surface.point(1.5, 0.),
                &[
                    (0., [155, 108, 54, 255]),
                    (0.5, [253, 224, 161, 255]),
                    (1., [164, 111, 49, 255]),
                ],
            ),
        );
        self.fill(&crest, &gray(5, 255), 0.027);
        self.fill(&crest, &ebony, 0.);
        self.rim(&crest, 0.009, &gray(8, 255));
        for lane in [-1., 0., 1.] {
            self.contact(lane, 0.228, 0.19);
        }
        for edge in [-1.37, 1.37] {
            self.screw(edge, 0.094, true);
        }
    }

    fn contact(&mut self, lane: f32, width: f32, depth: f32) {
        let Some(inlay) = self.surface.saddle(lane, width, depth) else {
            return;
        };
        self.rim(&inlay, 0.026, &gray(10, 239));
        self.fill(&inlay, &gray(23, 245), 0.);
        self.rim(&inlay, 0.009, &self.chrome());
        let [a, b] = self.surface.point(lane - width, 0.);
        let [c, d] = self.surface.point(lane + width, 0.);
        let [x, y] = self.surface.point(lane, 0.);
        let mut bar = PathBuilder::new();
        bar.move_to(a, b);
        bar.quad_to(2. * x - (a + c) * 0.5, 2. * y - (b + d) * 0.5, c, d);
        if let Some(bar) = bar.finish() {
            self.rim(&bar, 0.017, &gray(246, 255));
        }
    }

    fn screw(&mut self, across: f32, radius: f32, wheel: bool) {
        let Some(pin) = PathBuilder::from_circle(0., 0., 1.) else {
            return;
        };
        let [x, y] = self.surface.point(across, 0.);
        let size = radius * self.unit;
        let transform = |scale: f32, drop: f32| {
            Transform::from_row(
                size * scale,
                0.,
                0.,
                size * scale * 0.51,
                x,
                y + size * drop,
            )
        };
        let metal = tint(
            [-0.68, -0.68],
            [0.68, 0.68],
            &[
                (0., [75, 71, 59, 255]),
                (0.43, [255, 248, 224, 255]),
                (0.63, [173, 176, 170, 255]),
                (1., [43, 46, 49, 255]),
            ],
        );
        let mut disc = |scale, drop, paint: &Paint<'_>| {
            self.canvas
                .fill_path(&pin, paint, FillRule::Winding, transform(scale, drop), None);
        };
        disc(1.12, 0.10, &gray(5, 250));
        if wheel {
            disc(1., 0., &metal);
            disc(0.88, -0.17, &gray(24, 255));
            disc(0.7, -0.26, &metal);
            disc(0.28, -0.31, &gray(30, 255));
        } else {
            disc(1., 0., &metal);
            let mut slot = PathBuilder::new();
            slot.move_to(-0.58, 0.35);
            slot.line_to(0.58, -0.35);
            if let Some(slot) = slot.finish() {
                stroke(self.canvas, &slot, transform(1., 0.), 0.28, &gray(23, 245));
            }
        }
    }
}
