//! A frame can write either member of a rotating color pair. Learn addresses
//! only from the validated lens pass. Never predict a slot by frame parity.
#[derive(Default)]
pub(super) struct SceneTargets {
    depth: Option<u64>,
    colors: [Option<u64>; 2],
    recording: Option<u64>,
}

impl SceneTargets {
    pub(super) fn begin(&mut self, enabled: bool) {
        self.recording = None;
        if !enabled {
            *self = Self::default();
        }
    }

    pub(super) fn record(&mut self, color: u64, depth: u64) -> bool {
        if self.depth != Some(depth) || !self.colors.contains(&Some(color)) {
            return false;
        }
        *self.recording.get_or_insert(color) == color
    }

    pub(super) fn observe(&mut self, color: u64, depth: u64) -> bool {
        if self.depth != Some(depth) {
            self.depth = Some(depth);
            self.colors = [Some(color), None];
            return false;
        }
        if self.colors[0] != Some(color) {
            self.colors = [Some(color), self.colors[0]];
        }
        self.recording == Some(color)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotating_color_surfaces_share_depth_but_cannot_mix_in_one_pass() {
        let mut scene = SceneTargets::default();
        for color in [11, 22] {
            scene.begin(true);
            assert!(!scene.record(color, 9));
            assert!(!scene.observe(color, 9));
        }
        for color in [11, 22, 22, 11] {
            scene.begin(true);
            assert!(!scene.record(color, 10));
            assert!(scene.record(color, 9));
            assert!(!scene.record(33 - color, 9));
            assert!(scene.observe(color, 9));
        }
        scene.begin(true);
        assert!(scene.record(22, 9));
        assert!(!scene.observe(11, 9));
        scene.begin(false);
        assert!(!scene.record(11, 9));
    }

    #[test]
    fn replacing_the_depth_buffer_invalidates_all_previous_colors() {
        let mut scene = SceneTargets::default();
        scene.observe(11, 5);
        scene.observe(22, 5);
        assert!(scene.record(11, 5));
        assert!(!scene.observe(11, 6));
        scene.begin(true);
        assert!(!scene.record(22, 6));
        assert!(!scene.record(11, 5));
        assert!(scene.record(11, 6));
    }
}
