//! Preserve the game's animated neck material. Only the rails and strings
//! need a continuation because the original dividers share their mesh.
use super::Mark;

pub(super) struct Meter {
    pub offset: f32,
    pub scale: f32,
}

#[derive(Clone, Copy)]
pub(super) struct Segment {
    pub start: Mark,
    pub end: Mark,
}

#[derive(Clone)]
pub(super) struct Extension {
    pub rails: [[Option<Segment>; 2]; 2],
    pub strings: [[Option<Segment>; 2]; 3],
}

impl Extension {
    /// Reserve space around the native bar and its larger central medallion.
    /// The meter's local transform moves the gap independently of the camera.
    pub fn project(
        meter: Meter,
        spacing: f32,
        end_offset: f32,
        project: impl Fn(f32, f32) -> Option<Mark>,
    ) -> Option<Self> {
        let run = |across: f32| {
            let unit = spacing * meter.scale;
            let arch = across * across * 0.11;
            let back_clearance = if across == 0. { 0.81 } else { 0.57 };
            let front_clearance = if across == 0. { 0.92 } else { 0.45 };
            let center = meter.offset + (0.27 - arch) * unit;
            let section = |from: f32, to: f32| {
                if from <= to {
                    return Some(None);
                }
                Some(Some(Segment {
                    start: project(across, from)?,
                    end: project(across, to)?,
                }))
            };
            Some([
                section(0., (center + back_clearance * unit).max(end_offset))?,
                section((center - front_clearance * unit).min(0.), end_offset)?,
            ])
        };
        Some(Self {
            rails: [run(-1.5)?, run(1.5)?],
            strings: [run(-1.)?, run(0.)?, run(1.)?],
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strings_reach_the_near_edge_and_follow_the_moving_meter() {
        for offset in [-10., -14.] {
            for scale in [0.8, 1.2] {
                let ext = Extension::project(Meter { offset, scale }, 6., -25., |x, y| {
                    Some(Mark {
                        point: [x, y],
                        width: 0.1,
                    })
                })
                .unwrap();
                for [before, after] in ext.strings.iter().chain(&ext.rails) {
                    let (before, after) = (before.unwrap(), after.unwrap());
                    assert_eq!(before.start.point[1], 0.);
                    assert!(before.end.point[1] > offset);
                    assert!(after.start.point[1] < offset);
                    assert_eq!(after.end.point[1], -25.);
                }
            }
        }
    }
}
