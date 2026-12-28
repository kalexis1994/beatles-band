//! The viewport accepting a wheel gesture owns its fractional ticks.
//! Thumb travel and hit testing share the vector pass's projection.
use super::{Menu, PointerEvent, layout::ScreenKind};
use crate::{
    Input,
    binding_grid::{Grid, VISIBLE},
    desktop::Context,
};
use input_prompts::controls::Device;
use std::fmt::Write;

#[derive(Default)]
pub(crate) struct BindingScroll {
    pub wheel: i16,
    grab: Option<f32>,
    requested: Option<usize>,
    pub hot: bool,
}

struct ScrollBar {
    left: f32,
    x: f32,
    y: f32,
    length: f32,
    radius: f32,
    thumb_top: f32,
    thumb_height: f32,
    last: usize,
}

impl Grid {
    fn bar(&self) -> Option<ScrollBar> {
        if self.total <= VISIBLE {
            return None;
        }
        let pitch = self
            .rows
            .windows(2)
            .map(|pair| pair[1].y - pair[0].y)
            .min()? as f32;
        if pitch <= 0. {
            return None;
        }
        let x = self.track_x as f32;
        let y = self.rows[0].y as f32 - pitch * 0.4;
        let length = self.rows[VISIBLE - 1].y as f32 + pitch * 0.4 - y;
        let unit = length / self.total as f32;
        Some(ScrollBar {
            left: self.action_left as f32 - pitch * 0.35,
            x,
            y,
            length,
            radius: pitch * 0.46,
            thumb_top: y + self.first as f32 * unit,
            thumb_height: VISIBLE as f32 * unit,
            last: self.total - VISIBLE,
        })
    }

    pub fn draw_bar(&self, svg: &mut String) {
        let Some(bar) = self.bar() else { return };
        let (color, width) = if self.bar_hot {
            ("#fff4ac", 12)
        } else {
            ("#ffc735", 8)
        };
        let _ = write!(
            svg,
            r##"<g stroke-linecap="round"><path d="M{} {}v{}" stroke="#751907" stroke-width="6"/><path d="M{} {}v{}" stroke="{color}" stroke-width="{width}"/></g>"##,
            bar.x, bar.y, bar.length, bar.x, bar.thumb_top, bar.thumb_height
        );
    }
}

impl ScrollBar {
    fn contains(&self, [x, y]: [f32; 2]) -> bool {
        (self.left..=self.x + self.radius).contains(&x)
            && (self.y - self.radius * 0.3..=self.y + self.length + self.radius * 0.3).contains(&y)
    }

    fn position(&self, y: f32, grab: f32) -> usize {
        let range = self.length - self.thumb_height;
        let fraction = (y - self.y - self.thumb_height * grab) / range;
        (fraction.clamp(0., 1.) * self.last as f32).round() as usize
    }
}

impl BindingScroll {
    pub fn take(&mut self, first: usize, last: usize) -> Option<usize> {
        if let Some(position) = self.requested.take() {
            return Some(position.min(last));
        }
        let steps = self.wheel / 120;
        self.wheel %= 120;
        (steps != 0).then(|| first.saturating_add_signed(-isize::from(steps)).min(last))
    }

    fn pointer(&mut self, bar: &ScrollBar, point: [f32; 2], event: &PointerEvent) -> bool {
        let [x, y] = point;
        let over = !matches!(event, PointerEvent::Leave)
            && bar.contains(point)
            && (x - bar.x).abs() <= bar.radius;
        if let Some(grab) = self.grab {
            if !matches!(event, PointerEvent::Leave) {
                self.requested = Some(bar.position(y, grab));
            }
            if matches!(event, PointerEvent::Release) {
                self.grab = None;
            }
            self.hot = over || self.grab.is_some();
            return true;
        }
        self.hot = over;
        if over && matches!(event, PointerEvent::Press) {
            self.wheel = 0;
            let grab = (y - bar.thumb_top) / bar.thumb_height;
            if (bar.thumb_top - 5. ..=bar.thumb_top + bar.thumb_height + 5.).contains(&y) {
                self.grab = Some(grab.clamp(0., 1.));
            } else {
                self.requested = Some(bar.position(y, 0.5));
                self.grab = Some(0.5);
            }
        }
        over
    }
}

fn pixels([x, y]: [f32; 2]) -> [f32; 2] {
    [x * 1920., y * 1080.]
}

impl Input {
    fn binding_bar(&self) -> Option<ScrollBar> {
        if self.menu.shown.kind != ScreenKind::ControlSettings || !self.menu.fresh() {
            return None;
        }
        self.settings_art?.grid?.bar()
    }

    pub(super) fn bar_event(&mut self, point: [f32; 2], event: &PointerEvent) -> bool {
        let Some(bar) = self.binding_bar() else {
            self.binding_scroll = Default::default();
            return false;
        };
        if !self.binding_scroll.pointer(&bar, pixels(point), event) {
            return false;
        }
        self.menu.cancel();
        true
    }

    pub fn wheel(&mut self, point: [f32; 2], delta: i16) {
        if self.context != Context::Menu || self.capturing() || delta == 0 || !self.menu.fresh() {
            return;
        }
        if let Some(bar) = self.binding_bar() {
            if self.binding_scroll.grab.is_some() || !bar.contains(pixels(point)) {
                return;
            }
            self.binding_scroll.wheel = self.binding_scroll.wheel.saturating_add(delta);
        } else if self
            .song_dialog
            .as_ref()
            .is_some_and(|dialog| dialog.scrollable_at(point))
            || self.menu.can_scroll_at(point)
        {
            self.menu.wheel_delta = self.menu.wheel_delta.saturating_add(delta);
        } else {
            return;
        }
        self.menu.pointer.cancel();
        self.menu.position = None;
        self.last_controller = None;
        self.controls.active = Device::Mouse;
    }
}

impl Menu {
    fn can_scroll_at(&self, point: [f32; 2]) -> bool {
        self.shown.list.is_some_and(|list| list.count > list.slots)
            && !self.shown.scrolling()
            && self
                .shown
                .rows
                .iter()
                .map(|row| row.bounds)
                .reduce(super::Bounds::union)
                .is_some_and(|bounds| bounds.contains(point))
    }

    pub(super) fn wheel_action(&mut self) -> Option<super::Action> {
        let delta = -i32::from(self.wheel_delta / 120);
        self.wheel_delta %= 120;
        if delta == 0 {
            return None;
        }
        let list = self.shown.list?;
        let selected = self.shown.selected as i32;
        let delta = delta.clamp(-selected, list.count as i32 - 1 - selected);
        if delta == 0 {
            return None;
        }
        self.scroll(delta)
    }
}

#[cfg(test)]
mod tests;
