//! Project button feedback in the same track space as the authored notes.
//! Heights and dimensions below are in units of the local string spacing.
use super::{LAYOUT, Mark, Point};

// Crown the strike surface above the streak meter. The same local Z
// offset applies to the string, fret block and incoming gems. The Y axis
// remains the chart clock, including at the exact instant of a strum.
pub(super) fn deck_height(across: f32) -> f32 {
    0.13 - 0.044 * across * across
}

/// Three samples across each edge define the arc of the bridge. Sample
/// the chart origin separately to keep the contact center exact under
/// perspective, even when the near and far edges have different widths.
#[derive(Clone, Copy)]
pub(super) struct Plate {
    pub edges: [[Point; 3]; 3],
}

impl Plate {
    pub const HALF_DEPTH: f32 = 0.34;

    pub fn project(project: impl Fn(f32, f32, f32) -> Option<Point>) -> Option<Self> {
        let edge = |depth| {
            let at = |across| project(across, depth, deck_height(across));
            Some([at(-1.5)?, at(0.)?, at(1.5)?])
        };
        Some(Self {
            edges: [edge(Self::HALF_DEPTH)?, edge(0.)?, edge(-Self::HALF_DEPTH)?],
        })
    }
}

pub(super) const BLOCK_HALF_WIDTH: f32 = 0.212;
pub(super) const BLOCK_HALF_DEPTH: f32 = 0.11;
pub(super) const LIFT: f32 = 0.25;
// The top facet and the visible upper lip of each pick consume part of
// the headroom. Leave more glass above and below than on the sides.
const TOP_CLEARANCE: f32 = LIFT + 0.035;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Fret {
    Upper,
    Lower,
    Barre,
}

/// Only combine the rows of a single chart event or input snapshot.
/// Scoring continues to use both authored slots.
pub(super) fn frets(pressed: [bool; 5]) -> [Option<Fret>; 3] {
    let mut lanes = [None; 3];
    for (position, held) in LAYOUT.positions().into_iter().zip(pressed) {
        if held {
            let fret = &mut lanes[position.lane];
            *fret = Some(match (*fret, position.row) {
                (Some(_), _) => Fret::Barre,
                (None, 0) => Fret::Upper,
                (None, _) => Fret::Lower,
            });
        }
    }
    lanes
}

#[derive(Clone, Copy)]
pub(super) struct Block {
    pub front_top: [Point; 2],
    pub back_top: [Point; 2],
    pub fret: Fret,
    pub mark: Mark,
}

pub(super) fn project_blocks(
    pressed: [bool; 5],
    project: impl Fn(usize, f32, f32, f32) -> Option<Mark>,
) -> Option<[Option<Block>; 3]> {
    let mut blocks = [None; 3];
    for (lane, fret) in frets(pressed).into_iter().enumerate() {
        let Some(fret) = fret else { continue };
        let top = LIFT + TOP_CLEARANCE;
        let face = |depth| {
            Some([
                project(lane, -BLOCK_HALF_WIDTH, depth, top)?.point,
                project(lane, BLOCK_HALF_WIDTH, depth, top)?.point,
            ])
        };
        blocks[lane] = Some(Block {
            front_top: face(-BLOCK_HALF_DEPTH)?,
            back_top: face(BLOCK_HALF_DEPTH)?,
            fret,
            mark: project(lane, 0., 0., LIFT)?,
        });
    }
    Some(blocks)
}
