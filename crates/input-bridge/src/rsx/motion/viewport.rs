//! The scene raster grid is independent of the guest viewport, HUD and
//! swap chain. Bounds are guest pixel edges, not sample centers.
#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct SceneViewport {
    width: u32,
    height: u32,
    output_width: u32,
    output_height: u32,
}

impl SceneViewport {
    /// Sample roughly eight positions per output pixel. A smaller input
    /// spans more output pixels and needs a longer Halton sequence.
    pub(super) fn phase_count(self) -> u32 {
        let ratio = f64::from(self.output_width) / f64::from(self.width.max(1));
        (8.0 * ratio * ratio).clamp(8.0, 128.0) as u32
    }

    pub(super) fn scale_scissor(self, [left, top, right, bottom]: [i32; 4]) -> [i32; 4] {
        fn edge(value: i32, input: u32, output: u32) -> i32 {
            let numerator = u64::from(value.max(0) as u32) * u64::from(input);
            let extent = u64::from(output.max(1));
            ((numerator + extent / 2) / extent).min(u64::from(input)) as i32
        }
        let x = |value| edge(value, self.width, self.output_width);
        let y = |value| edge(value, self.height, self.output_height);
        [x(left), y(top), x(right.max(left)), y(bottom.max(top))]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn phase_counts_follow_the_actual_raster_width() {
        for (width, height, count) in [
            (1920, 1080, 8),
            (1280, 720, 18),
            (1129, 635, 23),
            (960, 540, 32),
        ] {
            let grid = SceneViewport {
                width,
                height,
                output_width: 1920,
                output_height: 1080,
            };
            assert_eq!(grid.phase_count(), count);
            assert_eq!(
                grid.scale_scissor([0, 0, 1920, 1080]),
                [0, 0, width as i32, height as i32]
            );
        }
    }
    #[test]
    fn enlarged_tiles_cover_each_canvas_pixel_once() {
        for (width, height) in [(2560, 1440), (3840, 2160)] {
            let grid = SceneViewport {
                width,
                height,
                output_width: 1920,
                output_height: 1080,
            };
            let mut edge = 0;
            for x in (0..1920).step_by(127) {
                let tile = grid.scale_scissor([x, 0, x + 127, 1080]);
                assert_eq!([tile[0], tile[1], tile[3]], [edge, 0, height as i32]);
                assert!(tile[2] > edge);
                edge = tile[2];
            }
            assert_eq!(edge, width as i32);
        }
    }

    #[test]
    fn adjoining_and_empty_scissors_keep_shared_edges_on_fractional_scales() {
        let grid = SceneViewport {
            width: 1129,
            height: 635,
            output_width: 1920,
            output_height: 1080,
        };
        let left = grid.scale_scissor([-20, 0, 753, 1080]);
        let right = grid.scale_scissor([753, 0, 4096, 1080]);
        let empty = grid.scale_scissor([753, 0, 753, 0]);
        assert_eq!(left[2], right[0]);
        assert_eq!(empty, [right[0], 0, right[0], 0]);
        assert_eq!(left[0], 0);
        assert_eq!(right[2], 1129);
    }
}
