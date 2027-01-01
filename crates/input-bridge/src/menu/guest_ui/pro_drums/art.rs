//! Revolve a stepped bell around the lane normal. Every vertex goes
//! through the active GemTrack camera, including the metallic lower lip.
use super::{
    Head,
    raster::{Tile, Vertex},
    widgets::Finish,
};
use resvg::tiny_skia::Pixmap;
use std::sync::LazyLock;

const SIDES: usize = 40;
static DIRECTIONS: LazyLock<[[f32; 2]; SIDES]> = LazyLock::new(|| {
    std::array::from_fn(|i| {
        let angle = std::f32::consts::TAU * i as f32 / SIDES as f32;
        [angle.cos(), angle.sin()]
    })
});

// Radius, height, alloy brightness and enamel contribution in lane units.
const BELL: &[[f32; 4]] = &[
    [0.445, 0.010, 0.14, 0.0],
    [0.465, 0.025, 0.28, 0.0],
    [0.465, 0.056, 1.27, 0.0],
    [0.447, 0.070, 1.15, 0.0],
    [0.437, 0.074, 0.39, 0.3],
    [0.422, 0.078, 0.98, 0.96],
    [0.362, 0.086, 0.83, 1.0],
    [0.350, 0.088, 0.34, 1.0],
    [0.338, 0.091, 1.12, 0.8],
    [0.298, 0.094, 0.98, 1.0],
    [0.268, 0.098, 0.25, 1.0],
    [0.250, 0.103, 0.83, 1.0],
    [0.175, 0.123, 1.1, 1.0],
    [0.023, 0.187, 1.04, 0.9],
    [0., 0.191, 1.2, 0.55],
];

// Rectangular heads are only needed when their native batch is shared
// with a cymbal. All other toms keep the original drawable.
const PAD: &[[f32; 4]] = &[
    [0.455, 0.0, 0.24, 0.0],
    [0.470, 0.028, 0.96, 0.0],
    [0.465, 0.063, 0.48, 0.0],
    [0.440, 0.084, 1.12, 0.0],
    [0.423, 0.088, 0.48, 1.0],
    [0.360, 0.108, 0.97, 1.0],
    [0.260, 0.122, 1.05, 1.0],
    [0., 0.126, 1.1, 0.92],
];

fn light(head: &Head, [x, y]: [f32; 2], [r, _, value, enamel]: [f32; 4]) -> [f32; 3] {
    let tint = match head.widget.finish {
        Finish::Phrase => [255., 246., 195.],
        Finish::Miss => [99., 80., 68.],
        Finish::Color(_) => [
            [240., 40., 22.],
            [255., 202., 11.],
            [28., 167., 255.],
            [102., 227., 30.],
        ][head.pad],
    };
    let metal = [255., 243., 206.];
    let gleam = if head.cymbal {
        let spoke = (0.65 * x + 0.76 * y).abs();
        0.55 + 0.39 * spoke + 0.46 * spoke.powi(12) - 0.15 * x
    } else {
        1.0 - 0.23 * y
    };
    let shine = if r < 0.001 { 1.0 } else { gleam };
    let brightness = if head.widget.finish == Finish::Miss {
        0.48
    } else {
        1.0
    };
    std::array::from_fn(|i| {
        let pigment = metal[i] * (1. - enamel) + tint[i] * enamel;
        let glint = 120. * (shine - 1.).max(0.);
        ((pigment * shine + glint) * value * brightness).clamp(0., 255.)
    })
}

fn project(head: &Head, offset: [f32; 2], vertices: &mut Vec<Vertex>) -> Option<()> {
    let profile = if head.cymbal { BELL } else { PAD };
    vertices.clear();
    for &ring in profile {
        let [r, h, _, _] = ring;
        for &direction in DIRECTIONS.iter() {
            let [mut x, mut y] = direction;
            if !head.cymbal {
                let scale = x.abs().max(y.abs());
                x /= scale;
                y *= 0.56 / scale;
            }
            let local = [x * r, y * r, h];
            let world = std::array::from_fn(|i| head.origin[i] + head.unit * local[i]);
            let ([u, v], depth) = head.camera.project_with_depth(world)?;
            let xy = [u * 1920. - offset[0], v * 1080. - offset[1]];
            if !xy.iter().all(|v| v.is_finite()) {
                return None;
            }
            vertices.push(Vertex {
                xy,
                inverse_depth: depth.recip(),
                color: light(head, direction, ring),
            });
        }
    }
    Some(())
}

pub(crate) fn draw(canvas: &mut Pixmap, heads: &[Head], offset: [f32; 2]) {
    if heads.is_empty() {
        return;
    }
    let mut vertices = Vec::with_capacity(BELL.len() * SIDES);
    let mut tile = Tile::default();
    for head in heads.iter().rev().filter(|head| head.opacity > 0) {
        if project(head, offset, &mut vertices).is_none() || tile.begin(canvas, &vertices).is_none()
        {
            continue;
        }
        for ring in (0..vertices.len() - SIDES).step_by(SIDES) {
            for i in 0..SIDES {
                let a = ring + i;
                let b = ring + (i + 1) % SIDES;
                tile.triangle([vertices[a], vertices[b], vertices[a + SIDES]]);
                if ring + 2 * SIDES < vertices.len() {
                    tile.triangle([vertices[b], vertices[b + SIDES], vertices[a + SIDES]]);
                }
            }
        }
        tile.resolve(canvas, head.opacity);
    }
}
