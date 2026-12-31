//! Project button feedback in the same track space as the authored notes.
//! Heights and dimensions below are in units of the local string spacing.
use super::{LAYOUT, Mark, Point};
use instrument_layout::Position;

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
const LIFT: f32 = 0.25;
// The top facet and the visible upper lip of each pick consume part of
// the headroom. Leave more glass above and below than on the sides.
const TOP_CLEARANCE: f32 = LIFT + 0.035;
const ROW_HEIGHT: f32 = 0.4;

#[derive(Clone, Copy)]
pub(super) struct Block {
    pub front_top: [Point; 2],
    pub back_top: [Point; 2],
    pub picks: [Option<(Position, Mark)>; 2],
}

pub(super) fn height(position: Position, slots: u16) -> f32 {
    let lower = Position { row: 1, ..position };
    let stacked = position.row == 0 && LAYOUT.slot(lower).is_some_and(|i| slots & (1 << i) != 0);
    if stacked { LIFT + ROW_HEIGHT } else { LIFT }
}

pub(super) fn project_blocks(
    pressed: [bool; 5],
    project: impl Fn(usize, f32, f32, f32) -> Option<Mark>,
) -> Option<[Option<Block>; 3]> {
    let mut blocks = [None; 3];
    let mask = pressed
        .iter()
        .enumerate()
        .fold(0, |mask, (i, down)| mask | (u16::from(*down) << i));
    for (lane, block) in blocks.iter_mut().enumerate() {
        let mut picks = [None; 2];
        let mut top = 0_f32;
        for (position, held) in LAYOUT.positions().into_iter().zip(pressed) {
            if position.lane == lane && held {
                let lift = height(position, mask);
                top = top.max(lift + TOP_CLEARANCE);
                picks[position.row] = Some((position, project(lane, 0., 0., lift)?));
            }
        }
        if top == 0. {
            continue;
        }
        let face = |depth| {
            Some([
                project(lane, -BLOCK_HALF_WIDTH, depth, top)?.point,
                project(lane, BLOCK_HALF_WIDTH, depth, top)?.point,
            ])
        };
        *block = Some(Block {
            front_top: face(-BLOCK_HALF_DEPTH)?,
            back_top: face(BLOCK_HALF_DEPTH)?,
            picks,
        });
    }
    Some(blocks)
}
