mod geometry;
mod layout;
mod pointer;

use geometry::LabelTransform;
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
    fn publish(&mut self) {
        let next = Layout::collect(&self.building);
        self.building.clear();
        // The outgoing and incoming selection can both be grey while focus
        // animates. Wait briefly for the same list without issuing more input.
        if self.pointer.awaiting_focus() && next.rows.is_empty() && self.focus_gap < 5 {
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
        if self.building.len() < 128 {
            self.building.push(label)
        }
        if self.position.is_none() {
            return HoverStyle::Original;
        }
        let is_hovered = self.pointer.hovered == Some(label.id);
        match label.role {
            Role::Row(_) | Role::Caption if is_hovered => HoverStyle::Highlight,
            Role::Row(_) if self.shown.rows.iter().any(|row| row.id == label.id) => {
                HoverStyle::Idle
            }
            _ => HoverStyle::Original,
        }
    }
}

// SAFETY: unique C symbols linked only by the Windows display adapter.
#[allow(unsafe_code)]
mod exports {
    use super::*;
    use crate::state;
    use input_prompts::controls::Device;

    #[unsafe(no_mangle)]
    pub extern "C" fn band_menu_frame() {
        state().menu.publish()
    }

    #[unsafe(no_mangle)]
    pub extern "C" fn band_pointer_event(x: f32, y: f32, event: u32) {
        let mut input = state();
        let menu = &mut input.menu;
        if event > 2 || !menu.fresh() {
            menu.cancel();
            return;
        }
        let hit = menu.shown.hit([x, y]);
        menu.position = Some([x, y]);
        menu.pointer.event(hit, event);
        if hit.is_some() {
            input.controls.active = Device::Mouse;
        }
    }

    /// # Safety
    /// The sink borrows an initialized transform and contiguous guest spans
    /// covering the indexed label and the first 64 KiB of its font until return.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn band_menu_label(
        transform: *const LabelTransform,
        vertices: *const u8,
        len: usize,
        font: *const u8,
        font_len: usize,
    ) -> u32 {
        if transform.is_null()
            || vertices.is_null()
            || font.is_null()
            || font_len != 65536
            || !(320..=512 * 320).contains(&len)
            || !len.is_multiple_of(320)
        {
            return 0;
        }
        // SAFETY: the caller checked both mappings and keeps the draw alive.
        let (transform, vertices, font) = unsafe {
            (
                &*transform,
                std::slice::from_raw_parts(vertices, len),
                std::slice::from_raw_parts(font, font_len),
            )
        };
        let signature = font.iter().fold(0xcbf29ce484222325u64, |h, b| {
            (h ^ u64::from(*b)).wrapping_mul(0x100000001b3)
        });
        transform
            .label(vertices, signature)
            .map_or(0, |label| state().menu.label(label) as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use input_prompts::controls::Button;
    use layout::Bounds;

    #[test]
    fn hover_is_steady_and_navigation_restores_animation() {
        let mut menu = Menu::default();
        let row = Label {
            id: 12,
            role: Role::Row(true),
            bounds: Bounds::between([0.3, 0.4], [0.7, 0.44]),
        };
        assert_eq!(menu.label(row), HoverStyle::Original);
        menu.publish();
        menu.position = Some([0.5, 0.42]);
        for _ in 0..3 {
            menu.label(row);
            menu.publish();
            assert_eq!(menu.label(row), HoverStyle::Highlight);
            menu.building.clear();
        }
        menu.position = Some([0.1, 0.1]);
        menu.label(row);
        menu.publish();
        assert_eq!(menu.label(row), HoverStyle::Idle);
        menu.cancel();
        assert_eq!(menu.label(row), HoverStyle::Original);
    }

    #[test]
    fn a_fast_click_survives_the_colour_transition_but_never_confirms_early() {
        let mut menu = Menu::default();
        let first = Label {
            id: 11,
            role: Role::Row(true),
            bounds: Bounds::between([0.25, 0.45], [0.75, 0.49]),
        };
        let second = Label {
            id: 12,
            role: Role::Row(false),
            bounds: Bounds::between([0.3, 0.5], [0.7, 0.54]),
        };
        menu.label(first);
        menu.label(second);
        menu.publish();
        menu.position = Some([0.5, 0.52]);
        menu.pointer.event(Some(12), 1);
        menu.pointer.event(Some(12), 2);
        assert_eq!(menu.read(), Button::Down as u16);
        let old = Label {
            role: Role::Row(false),
            ..first
        };
        for _ in 0..4 {
            assert_eq!(menu.label(old), HoverStyle::Idle);
            assert_eq!(menu.label(second), HoverStyle::Highlight);
            menu.publish();
            assert_eq!(menu.read(), 0);
        }
        menu.label(old);
        menu.label(Label {
            role: Role::Row(true),
            ..second
        });
        menu.publish();
        assert_eq!(menu.read(), 0);
        assert_eq!(menu.read(), Button::Cross as u16);
        assert_eq!(menu.read(), 0);
    }

    #[test]
    fn footer_uses_the_caption_and_neighbouring_button() {
        let mut menu = Menu::default();
        let caption = Label {
            id: 2,
            role: Role::Caption,
            bounds: Bounds::between([0.77, 0.9], [0.87, 0.93]),
        };
        menu.label(caption);
        menu.label(Label {
            id: 3,
            role: Role::Prompt(Button::Cross),
            bounds: Bounds::between([0.88, 0.9], [0.9, 0.93]),
        });
        menu.publish();
        let hit = menu.shown.hit([0.8, 0.91]);
        assert_eq!(hit, Some(2));
        assert_eq!(menu.shown.hit([0.89, 0.91]), hit);
        menu.pointer.event(hit, 1);
        menu.pointer.event(hit, 2);
        assert_eq!(menu.read(), Button::Cross as u16);
        assert_eq!(menu.read(), 0);
    }
}
