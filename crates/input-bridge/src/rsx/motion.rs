//! Motion belongs to the renderer and a single validated color/depth pair.
//! Never use draw order to associate instances. A shared mesh with multiple
//! transforms has no unambiguous predecessor without a guest instance ID.
use std::collections::HashMap;

#[allow(unsafe_code)]
mod bridge;
mod shader;
pub(super) use shader::pair as shader_pair;
mod targets;
mod viewport;

type Bank = [[u32; 4]; 514];
const MAX_DRAWS: usize = 2048;

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
struct Geometry {
    program: u64,
    stream: u64,
    vertices: u64,
    topology: u64,
}

impl Geometry {
    /// Fingerprint the complete compact streams. They can span several MB per
    /// frame and guest addresses can be reused for different meshes.
    fn from_streams(
        program: u64,
        stream: u64,
        vertices: &[u8],
        indices: &[u8],
        resident: Option<&u64>,
    ) -> Self {
        Self {
            program,
            stream,
            vertices: resident
                .copied()
                .unwrap_or_else(|| xxhash_rust::xxh3::xxh3_64(vertices)),
            topology: xxhash_rust::xxh3::xxh3_64(indices),
        }
    }
}

#[derive(Default)]
pub(super) struct History {
    targets: targets::SceneTargets,
    previous: HashMap<Geometry, Option<Box<Bank>>>,
    current: HashMap<Geometry, Option<Box<Bank>>>,
    matched: u32,
    draws: u32,
    phase: u32,
    phase_count: u32,
}

impl History {
    fn advance(&mut self, continuous: bool) {
        self.previous.clear();
        if continuous {
            std::mem::swap(&mut self.previous, &mut self.current);
            self.phase = (self.phase + 1) % self.phase_count.max(8);
        } else {
            self.current.clear();
            self.phase = 0;
        }
        self.draws = 0;
        self.matched = 0;
    }

    /// Use the same subpixel sample for every draw in a scene. The SDK
    /// consumes pixel offsets. D3D clip Y increases in the other direction.
    fn jitter(&self) -> [f32; 2] {
        let radical_inverse = |base: u32| {
            let mut value = self.phase + 1;
            let mut weight = 1.0;
            let mut result = -0.5;
            while value != 0 {
                weight /= base as f32;
                result += (value % base) as f32 * weight;
                value /= base;
            }
            result
        };
        [radical_inverse(2), radical_inverse(3)]
    }

    fn record(&mut self, key: Geometry, current: &Bank, prior: &mut Bank) {
        self.draws += 1;
        if let std::collections::hash_map::Entry::Occupied(mut instance) = self.current.entry(key) {
            instance.insert(None);
            prior.copy_from_slice(current);
            return;
        }
        if self.current.len() >= MAX_DRAWS {
            prior.copy_from_slice(current);
            return;
        }
        let bank = if let Some(Some(mut bank)) = self.previous.remove(&key) {
            self.matched += 1;
            prior.copy_from_slice(&*bank);
            bank.copy_from_slice(current);
            bank
        } else {
            prior.copy_from_slice(current);
            Box::new(*current)
        };
        self.current.insert(key, Some(bank));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const MESH: Geometry = Geometry {
        program: 12,
        stream: 25,
        vertices: 3,
        topology: 6,
    };
    #[test]
    fn reused_addresses_require_identical_vertices_and_topology() {
        let mut vertices = vec![0; 8192];
        let mesh = Geometry::from_streams(1, 2, &vertices, &[0, 1, 2], None);
        assert!(mesh == Geometry::from_streams(1, 2, &vertices.clone(), &[0, 1, 2], None));
        assert!(mesh == Geometry::from_streams(1, 2, &[], &[0, 1, 2], Some(&mesh.vertices)));
        assert!(mesh != Geometry::from_streams(1, 2, &[], &[1, 0, 2], Some(&mesh.vertices)));
        vertices[3907] = 1;
        assert!(mesh != Geometry::from_streams(1, 2, &vertices, &[0, 1, 2], None));
    }

    #[test]
    fn tracks_camera_and_bones_across_reordered_draws_and_resets_on_discontinuity() {
        let mut history = History::default();
        let mut previous = [[0; 4]; 514];
        let mut bank = previous;
        bank[2][0] = 123;
        bank[392][3] = 456;
        let other = Geometry { stream: 26, ..MESH };
        history.record(MESH, &bank, &mut previous);
        history.record(other, &[[0; 4]; 514], &mut previous);
        history.advance(true);
        let now = [[42; 4]; 514];
        history.record(other, &now, &mut previous);
        history.record(MESH, &now, &mut previous);
        assert_eq!(previous, bank);
        assert_eq!(history.matched, 2);
        history.advance(false);
        history.record(MESH, &bank, &mut previous);
        assert_eq!(previous, bank);
        assert_eq!(history.matched, 0);
    }

    #[test]
    fn changed_mesh_and_ambiguous_instances_do_not_borrow_transforms() {
        let mut history = History::default();
        let mut prior = [[0; 4]; 514];
        let now = [[1; 4]; 514];
        history.record(MESH, &now, &mut prior);
        history.record(MESH, &now, &mut prior);
        history.advance(true);
        history.record(MESH, &now, &mut prior);
        history.advance(true);
        history.record(
            Geometry {
                vertices: 4,
                ..MESH
            },
            &now,
            &mut prior,
        );
        assert_eq!(history.matched, 0);
    }

    #[test]
    fn subpixel_sequence_repeats_without_advancing_between_draws() {
        let mut history = History::default();
        let first = history.jitter();
        for _ in 0..8 {
            let sample = history.jitter();
            assert_eq!(sample, history.jitter());
            assert!(sample.iter().all(|v| v.abs() < 0.5));
            history.advance(true);
        }
        assert_eq!(first, history.jitter());
    }
}
