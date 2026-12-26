mod geometry;
mod layout;
mod pointer;
mod scene_highlight;

use layout::{Label, Layout, Role};
use pointer::Pointer;
use std::time::{Duration, Instant};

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
    building: Vec<Label>,
    shown: Layout,
    pointer: Pointer,
    published: Option<Instant>,
    position: Option<[f32; 2]>,
    focus_gap: u8,
}

impl Menu {
    fn draw(&mut self, mut label: Label, transform: &mut geometry::LabelTransform) -> HoverStyle {
        if self.position.is_some()
            && label.role.is_row()
            && let Some(previous) = self.shown.rows.iter().find(|row| row.id == label.id)
        {
            transform.stabilize(&mut label.bounds, previous.bounds);
        }
        match (label.role, self.label(label)) {
            (Role::SceneRow(_), HoverStyle::Highlight) => HoverStyle::SceneHighlight,
            (Role::SceneRow(_), HoverStyle::Idle) => HoverStyle::SceneIdle,
            (_, style) => style,
        }
    }

    fn publish(&mut self) {
        // A host present can split a guest frame before its first label.
        // Retain the last geometry for drawing, but suspend pad input until
        // the next UI pass confirms the targets. Never refresh stale hits.
        if self.building.is_empty() && self.fresh() {
            self.focus_gap = self.focus_gap.saturating_add(1);
            return;
        }
        let next = Layout::collect(&self.building);
        self.building.clear();
        // The outgoing and incoming selection can both be grey while focus
        // animates. Wait briefly for the same list without issuing more input.
        if self.pointer.awaiting_focus()
            && next.rows.is_empty()
            && self.focus_gap < 5
            && self.fresh()
        {
            self.focus_gap += 1;
            return;
        }
        self.focus_gap = 0;
        self.pointer.update(&self.shown, &next);
        // The list can move or be rebuilt under a stationary mouse. Re-evaluate
        // hover only. Press/release and queued clicks never migrate to a new list.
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
    }
    pub fn read(&mut self) -> u16 {
        if self.focus_gap > 0 {
            return 0;
        }
        if !self.fresh() {
            self.pointer.cancel();
            return 0;
        }
        self.pointer.read(&self.shown)
    }
    fn label(&mut self, label: Label) -> HoverStyle {
        // Live Draw may submit multiple passes between two frame callbacks.
        // Keep the latest state of each item, including its focus colour.
        if let Some(previous) = self.building.iter_mut().find(|item| item.id == label.id) {
            *previous = label;
        } else if self.building.len() < 128 {
            self.building.push(label)
        }
        if self.position.is_none() {
            return HoverStyle::Original;
        }
        let is_hovered = self.pointer.hovered == Some(label.id);
        match label.role {
            Role::Row(_) | Role::SceneRow(_) | Role::Caption if is_hovered => HoverStyle::Highlight,
            role if role.is_row() && self.shown.rows.iter().any(|row| row.id == label.id) => {
                HoverStyle::Idle
            }
            _ => HoverStyle::Original,
        }
    }
}

// SAFETY: unique C symbols linked only by the Windows display adapter.
#[allow(unsafe_code)]
mod native_input;

#[cfg(test)]
mod interaction_tests;
