//! Small depth-tested tile for a single drum head. The rest of the track
//! stays in the native render pass. Four samples per pixel smooth the rim.
use resvg::tiny_skia::Pixmap;

#[derive(Clone, Copy, Default)]
pub(super) struct Vertex {
    pub xy: [f32; 2],
    pub inverse_depth: f32,
    pub color: [f32; 3],
}

#[derive(Clone, Copy, Default)]
struct Sample {
    inverse_depth: f32,
    color: [u8; 3],
}

#[derive(Default)]
pub(super) struct Tile {
    origin: [usize; 2],
    extent: [usize; 2],
    samples: Vec<Sample>,
}

impl Tile {
    pub fn begin(&mut self, canvas: &Pixmap, vertices: &[Vertex]) -> Option<()> {
        for (axis, limit) in [canvas.width(), canvas.height()].into_iter().enumerate() {
            let mut min = limit as f32;
            let mut max = 0f32;
            for v in vertices {
                min = min.min(v.xy[axis]);
                max = max.max(v.xy[axis]);
            }
            let start = min.floor().max(0.) as usize;
            let end = max.ceil().min(limit as f32) as usize;
            self.origin[axis] = start;
            self.extent[axis] = end.checked_sub(start)?;
        }
        let count = self.extent[0] * self.extent[1] * 4;
        if count == 0 {
            return None;
        }
        self.samples.clear();
        self.samples.resize(count, Sample::default());
        Some(())
    }

    pub fn triangle(&mut self, corners: [Vertex; 3]) {
        let [width, height] = self.extent.map(|n| n * 2);
        let [[ax, ay], [bx, by], [cx, cy]] = corners.map(|v| {
            [
                (v.xy[0] - self.origin[0] as f32) * 2.,
                (v.xy[1] - self.origin[1] as f32) * 2.,
            ]
        });
        let det = (bx - ax) * (cy - ay) - (cx - ax) * (by - ay);
        if det.abs() < 0.0001 {
            return;
        }
        let x0 = ax.min(bx).min(cx).floor() as usize;
        let x1 = (ax.max(bx).max(cx).ceil() as usize).min(width);
        let y0 = ay.min(by).min(cy).floor() as usize;
        let y1 = (ay.max(by).max(cy).ceil() as usize).min(height);
        let [a, b, c] = corners;
        for y in y0..y1 {
            let dy = y as f32 + 0.5 - ay;
            for x in x0..x1 {
                let dx = x as f32 + 0.5 - ax;
                let u = (dx * (cy - ay) - dy * (cx - ax)) / det;
                let v = (dy * (bx - ax) - dx * (by - ay)) / det;
                let w = 1. - u - v;
                if w.min(u).min(v) < -0.00001 {
                    continue;
                }
                let depth = w * a.inverse_depth + u * b.inverse_depth + v * c.inverse_depth;
                let sample = &mut self.samples[y * width + x];
                if depth <= sample.inverse_depth {
                    continue;
                }
                sample.inverse_depth = depth;
                sample.color = std::array::from_fn(|i| {
                    (w * a.color[i] + u * b.color[i] + v * c.color[i]) as u8
                });
            }
        }
    }

    pub fn resolve(&self, canvas: &mut Pixmap, opacity: u8) {
        let [width, height] = self.extent;
        let stride = canvas.width() as usize;
        let pixels = canvas.data_mut();
        for y in 0..height {
            for x in 0..width {
                let base = (2 * y) * 2 * width + 2 * x;
                let mut sum = [0u16; 4];
                for i in [base, base + 1, base + width * 2, base + width * 2 + 1] {
                    let sample = self.samples[i];
                    if sample.inverse_depth > 0. {
                        for (total, c) in sum.iter_mut().zip(sample.color) {
                            *total += u16::from(c);
                        }
                        sum[3] += 255;
                    }
                }
                if sum[3] == 0 {
                    continue;
                }
                let start = ((self.origin[1] + y) * stride + self.origin[0] + x) * 4;
                let opacity = u32::from(opacity);
                let remaining = 1020 - u32::from(sum[3] / 255) * opacity;
                for (channel, value) in pixels[start..start + 4].iter_mut().zip(sum) {
                    *channel =
                        ((u32::from(value) * opacity + remaining * u32::from(*channel) + 510)
                            / 1020) as u8;
                }
            }
        }
    }
}
