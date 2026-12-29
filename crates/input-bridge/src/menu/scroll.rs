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
    track_pointer: Option<[f32; 2]>,
    requested: Option<usize>,
    pub hot: bool,
}

#[derive(Clone, Copy)]
pub(super) struct ScrollBar {
    left: f32,
    x: f32,
    y: f32,
    length: f32,
    radius: f32,
    thumb_top: f32,
    thumb_height: f32,
    last: usize,
    first_focus: u32,
    last_focus: u32,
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
            first_focus: 0,
            last_focus: 0,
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
    pub(super) fn from_thumb(
        middle: f32,
        x: f32,
        top: f32,
        bottom: f32,
        list: super::layout::ListWindow,
        first_focus: u32,
        last_focus: u32,
    ) -> Option<Self> {
        let thumb_height = (bottom - top) * 1080.;
        let pitch = thumb_height / list.slots as f32;
        let length = pitch * list.count as f32;
        let y = top * 1080. - pitch * list.first as f32;
        if !(1.0..=1080.).contains(&length)
            || pitch <= 0.
            || middle >= x
            || y < 0.
            || y + length > 1080.
        {
            return None;
        }
        if first_focus > last_focus || last_focus >= list.slots {
            return None;
        }
        Some(Self {
            first_focus,
            last_focus,
            left: (2. * middle - x) * 1920.,
            x: x * 1920.,
            y,
            length,
            radius: (length / list.slots as f32) * 0.25,
            thumb_top: top * 1080.,
            thumb_height,
            last: (list.count - list.slots) as usize,
        })
    }

    fn contains(&self, [x, y]: [f32; 2]) -> bool {
        (self.left..=self.x + self.radius).contains(&x)
            && (self.y - self.radius * 0.3..=self.y + self.length + self.radius * 0.3).contains(&y)
    }

    fn position(&self, y: f32, grab: f32) -> usize {
        let range = self.length - self.thumb_height;
        let fraction = (y - self.y - self.thumb_height * grab) / range;
        (fraction.clamp(0., 1.) * self.last as f32).round() as usize
    }

    fn on_track(&self, point: [f32; 2]) -> bool {
        self.contains(point) && (point[0] - self.x).abs() <= self.radius
    }

    fn on_thumb(&self, point: [f32; 2]) -> bool {
        self.on_track(point)
            && (self.thumb_top - 5. ..=self.thumb_top + self.thumb_height + 5.).contains(&point[1])
    }
}

/// Projected extent of the validated song list mesh in the UI design grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SongThumb {
    x: i32,
    top: i32,
    height: i32,
    width: i32,
}

impl SongThumb {
    pub(crate) fn svg(self, width: u32, height: u32, left: u32, top: u32) -> String {
        let x = self.x - left as i32;
        let y = self.top - top as i32;
        let length = self.height;
        let core = self.width;
        let rim = core + 4;
        let glow = core + 10;
        format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}">
            <g transform="translate({x} {y})" fill="none">
              <path d="M0 0v{length}" stroke="#ffaf17" stroke-width="{glow}" opacity=".22"/>
              <path d="M0 0v{length}" stroke="#ffe12d" stroke-width="{rim}"/>
              <path d="M0 0v{length}" stroke="#fff6ac" stroke-width="{core}"/>
            </g></svg>"##
        )
    }
}

impl BindingScroll {
    pub fn take(&mut self, first: usize, last: usize) -> Option<usize> {
        self.take_window(first, last, 1)
    }

    fn take_window(&mut self, first: usize, last: usize, rows_per_tick: isize) -> Option<usize> {
        if let Some(position) = self.requested.take() {
            return Some(position.min(last));
        }
        let steps = self.wheel / 120;
        self.wheel %= 120;
        (steps != 0).then(|| {
            first
                .saturating_add_signed(-isize::from(steps) * rows_per_tick)
                .min(last)
        })
    }

    fn pointer(&mut self, bar: &ScrollBar, point: [f32; 2], event: &PointerEvent) -> bool {
        let y = point[1];
        let over = !matches!(event, PointerEvent::Leave) && bar.on_track(point);
        self.track_pointer = over.then_some(point);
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
            if bar.on_thumb(point) {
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
        if let Some(bar) = self.menu.shown.song_bar
            && self.menu.fresh()
            && self.menu.song_scroll.pointer(&bar, pixels(point), event)
        {
            self.menu.pointer.cancel();
            self.menu.position = None;
            self.menu.wheel_delta = 0;
            return true;
        }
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
        if self.menu.song_scroll.grab.is_some() {
            return;
        }
        if let Some(bar) = self.binding_bar() {
            if self.binding_scroll.grab.is_some() || !bar.contains(pixels(point)) {
                return;
            }
            self.binding_scroll.wheel = self.binding_scroll.wheel.saturating_add(delta);
        } else if let Some(bar) = self.menu.shown.song_bar {
            self.menu.song_scroll.track_pointer =
                bar.on_track(pixels(point)).then_some(pixels(point));
            if !bar.contains(pixels(point)) {
                return;
            }
            let scroll = &mut self.menu.song_scroll;
            scroll.wheel = scroll.wheel.saturating_add(delta);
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
    pub(crate) fn song_thumb_highlight(&self) -> Option<SongThumb> {
        let bar = self.shown.song_bar?;
        let scroll = &self.song_scroll;
        // Recheck the current mesh even when the wheel moved it under a stationary mouse.
        let active = scroll.grab.is_some() || scroll.track_pointer.is_some_and(|p| bar.on_thumb(p));
        (self.fresh() && active).then(|| SongThumb {
            x: bar.x.round() as i32,
            top: bar.thumb_top.round() as i32,
            height: bar.thumb_height.round().max(1.) as i32,
            width: bar.radius.round().max(1.) as i32,
        })
    }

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
        if let Some(bar) = self.shown.song_bar {
            let list = self.shown.list?;
            // Wheel and thumb both address the viewport. Changing focus alone
            // can leave the first row stationary for several wheel ticks.
            let first = self
                .song_scroll
                .take_window(list.first as usize, bar.last, 3)? as u32;
            if first == list.first {
                return None;
            }
            let selected = self.shown.selected;
            let selected = if selected < first {
                first + bar.first_focus
            } else if selected >= first + list.slots {
                first + bar.last_focus
            } else {
                selected
            };
            return Some(super::Action::SetListWindow {
                component: list.component,
                selected,
                first,
            });
        }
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
