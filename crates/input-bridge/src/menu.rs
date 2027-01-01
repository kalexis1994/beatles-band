mod cursor_fade;
mod dispatch;
mod feedback;
pub(crate) use feedback::Cue;
#[cfg(test)]
mod dispatch_tests;
mod geometry;
mod guest_message;
#[cfg(any(windows, target_os = "linux", test))]
mod guest_ui;
pub(crate) use guest_ui::live_track;
pub(crate) use guest_ui::pro_drums;
mod layout;
pub(crate) use guest_ui::song_manager::Dialog as SongDialog;
mod pointer;
mod scene_highlight;
mod scroll;
pub(crate) use scroll::{BindingScroll, SongThumb};
mod slider;
mod slider_message;
pub(crate) mod updates;

const BAND_UI: u32 = 0x00bc_1558;

use geometry::{Label, Role};
pub(crate) use layout::Bounds;
use layout::Layout;
use pointer::{Pointer, PointerEvent};
use std::time::{Duration, Instant};

pub(crate) use dispatch::Action;
pub(crate) use native_input::{GuestCall, Poll};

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
    cursor: cursor_fade::CursorFade,
    pointer: Pointer,
    wheel_delta: i16,
    song_scroll: BindingScroll,
    sliders: slider::SliderInput,
    published: Option<Instant>,
    position: Option<[f32; 2]>,
    scene_sizes: Vec<(u32, Bounds)>,
    settings_viewport: Option<[f32; 2]>,
}

impl Menu {
    pub(crate) fn playing(&self) -> bool {
        self.shown.playing()
    }

    pub(crate) fn publish(&mut self, next: Layout) {
        self.cursor.observe(&next, Instant::now());
        if !self.fresh() {
            self.cancel();
        }
        let keep_scroll =
            self.shown.same_list(&next) && self.shown.song_bar.is_some() && next.song_bar.is_some();
        let tracking = self.shown.same_list(&next) && self.pointer.tracks_click(next.selected);
        if next.scrolling() {
            // No new hit targets until the list settles. Keep the timestamp
            // of the last stable snapshot so a stalled animation expires.
            if !tracking && !keep_scroll {
                self.cancel();
            }
            if keep_scroll {
                self.published = Some(Instant::now());
            }
            self.shown = next;
            return;
        }
        if self.shown.same_rows(&next) {
            self.pointer.reconcile_prompts(&self.shown, &next);
        } else {
            if keep_scroll && !tracking {
                self.pointer.cancel();
                self.position = None;
                self.scene_sizes.clear();
            } else if tracking && next.rows.iter().any(|row| row.id == next.selected) {
                self.pointer.leave();
                self.position = None;
                self.scene_sizes.clear();
            } else {
                self.cancel();
            }
        }
        if !self.pointer.accepts_focus(&next) {
            // A stationary cursor must not retry a rejected request.
            self.cancel();
        }
        self.pointer.hovered = self
            .sliders
            .row()
            .or_else(|| self.position.and_then(|point| next.hit(point)));
        self.shown = next;
        self.published = Some(Instant::now());
    }
    fn pointer_event(&mut self, point: [f32; 2], event: PointerEvent) -> bool {
        if !self.fresh() {
            self.cancel();
            return false;
        }
        if self.shown.scrolling() {
            if matches!(event, PointerEvent::Press | PointerEvent::Release) {
                self.cancel();
            }
            return false;
        }
        self.position = (!matches!(event, PointerEvent::Leave)).then_some(point);
        if self.sliders.event(&self.shown, point, &event) {
            self.pointer.cancel();
            self.pointer.hovered = self.sliders.row();
            return true;
        }
        let hit = self.position.and_then(|point| self.shown.hit(point));
        self.pointer.event(hit, event);
        hit.is_some()
    }
    fn fresh(&self) -> bool {
        self.published
            .is_some_and(|time| time.elapsed() < Duration::from_millis(300))
    }
    pub(crate) fn controller_pressed(&mut self) {
        // Other players can navigate their own difficulties during a click.
        if self.shown.kind != layout::ScreenKind::Difficulty {
            self.cancel();
        }
    }
    pub fn cancel(&mut self) {
        self.wheel_delta = 0;
        self.song_scroll = Default::default();
        self.position = None;
        self.pointer.cancel();
        self.sliders = slider::SliderInput::default();
        self.scene_sizes.clear();
    }
    pub(crate) fn scroll(&self, delta: i32) -> Option<Action> {
        let list = self.shown.list?;
        Some(Action::Scroll {
            component: list.component,
            delta,
        })
    }
    pub(crate) fn read(&mut self) -> Action {
        if !self.fresh() {
            self.cancel();
            return Action::None;
        }
        if self.shown.scrolling() {
            return Action::None;
        }
        if self.sliders.row().is_some() {
            return self.sliders.poll(&self.shown).unwrap_or_else(|| {
                self.cancel();
                Action::None
            });
        }
        if let Some(action) = self.wheel_action() {
            return action;
        }
        self.pointer.read(&self.shown)
    }

    // A draw may be skipped or repeated. Its only effect is cosmetic.
    fn draw(&mut self, mut label: Label, transform: &mut geometry::LabelTransform) -> HoverStyle {
        // Control Settings owns the state of each native label. Two cells
        // share one action label, so an anchor cannot identify its column.
        if self.shown.kind == layout::ScreenKind::ControlSettings && label.role != Role::Caption {
            return HoverStyle::Original;
        }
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
        if label.role == Role::Row {
            transform.use_component_scale(target.scale);
        } else if label.role == Role::SceneRow {
            if let Some((_, previous)) = self.scene_sizes.iter().find(|(id, _)| *id == target.id) {
                transform.stabilize(&mut label.bounds, *previous);
            } else {
                self.scene_sizes.push((target.id, label.bounds));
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
#[cfg(test)]
mod list_interaction_tests;
#[cfg(test)]
mod slider_tests;
