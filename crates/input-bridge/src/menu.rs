mod geometry;
#[cfg(any(windows, test))]
mod guest_ui;
mod layout;
mod pointer;
mod scene_highlight;

use geometry::{Label, Role};
use layout::{Bounds, Layout};
use pointer::Pointer;
use std::time::{Duration, Instant};

pub(crate) use native_input::snapshot;

// Values shared with native/menu_draw.cpp.
#[derive(Debug, PartialEq, Eq)]
#[repr(u32)]
enum HoverStyle {
    Original,
    Highlight,
    Idle,
    SceneHighlight,
    SceneIdle,
}

#[derive(Default)]
pub(crate) struct Menu {
    shown: Layout,
    pointer: Pointer,
    published: Option<Instant>,
    position: Option<[f32; 2]>,
    draw_sizes: Vec<(u32, Bounds)>,
}

impl Menu {
    pub(crate) fn publish(&mut self, next: Layout) {
        if !self.fresh() {
            self.cancel();
        }
        if !self.shown.same_targets(&next) {
            self.draw_sizes.clear();
        }
        self.pointer.update(&self.shown, &next);
        self.pointer.hovered = self.position.and_then(|point| next.hit(point));
        self.shown = next;
        self.published = Some(Instant::now());
    }
    fn fresh(&self) -> bool {
        self.published
            .is_some_and(|time| time.elapsed() < Duration::from_millis(300))
    }
    pub fn cancel(&mut self) {
        self.position = None;
        self.pointer.cancel();
        self.draw_sizes.clear();
    }
    pub fn read(&mut self) -> u16 {
        if !self.fresh() {
            self.cancel();
            return 0;
        }
        self.pointer.read(&self.shown)
    }

    // A draw may be skipped or repeated. Its only effect is cosmetic.
    fn draw(&mut self, mut label: Label, transform: &mut geometry::LabelTransform) -> HoverStyle {
        if self.position.is_none() || !self.fresh() {
            return HoverStyle::Original;
        }
        let targets = if label.role == Role::Caption {
            &self.shown.prompts
        } else {
            &self.shown.rows
        };
        let Some(target) = targets.iter().find(|item| {
            item.anchor
                .iter()
                .zip(label.anchor)
                .all(|(a, b)| (a - b).abs() < 0.001)
        }) else {
            return HoverStyle::Original;
        };
        if label.role != Role::Caption {
            if let Some((_, previous)) = self.draw_sizes.iter().find(|(id, _)| *id == target.id) {
                transform.stabilize(&mut label.bounds, *previous);
            } else {
                self.draw_sizes.push((target.id, label.bounds));
                let size = label.bounds;
                transform.stabilize(&mut label.bounds, size);
            }
        }
        match (label.role, self.pointer.hovered == Some(target.id)) {
            (Role::SceneRow, true) => HoverStyle::SceneHighlight,
            (Role::SceneRow, false) => HoverStyle::SceneIdle,
            (Role::Caption, false) => HoverStyle::Original,
            (_, true) => HoverStyle::Highlight,
            (_, false) => HoverStyle::Idle,
        }
    }
}

// SAFETY: unique C symbols linked only by the Windows display adapter.
#[allow(unsafe_code)]
mod native_input;

#[cfg(test)]
mod interaction_tests;
