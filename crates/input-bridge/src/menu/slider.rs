//! Horizontal, discrete sliders. Mouse coordinates stay in client fractions.
use super::{Action, Layout, pointer::PointerEvent};

#[derive(Clone, Copy)]
pub(super) struct Slider {
    pub row: u32,
    pub component: u32,
    pub start: f32,
    pub end: f32,
    pub center_y: f32,
    pub half_height: f32,
    pub current: u32,
    pub last: u32,
}

impl Slider {
    fn spacing(self) -> f32 {
        (self.end - self.start) / self.last as f32
    }

    pub fn contains(self, [x, y]: [f32; 2]) -> bool {
        let margin = self.spacing() * 0.75;
        (self.start - margin..=self.end + margin).contains(&x)
            && (y - self.center_y).abs() <= self.half_height
    }

    fn grab(self, x: f32) -> Drag {
        let offset = x - (self.start + self.current as f32 * self.spacing());
        // Keep the point grabbed on the handle. Track clicks seek immediately.
        let offset = if offset.abs() <= self.spacing() * 0.5 {
            offset
        } else {
            0.
        };
        Drag {
            slider: self,
            offset,
            x,
            released: false,
            phase: Phase::Start,
        }
    }
}

enum Phase {
    Start,
    Focusing,
    Opening,
    Editing,
    Stepping(u32),
    Closing,
}

struct Drag {
    slider: Slider,
    offset: f32,
    x: f32,
    released: bool,
    phase: Phase,
}

impl Drag {
    fn row(&self) -> u32 {
        self.slider.row
    }

    fn update(&mut self, x: f32, event: &PointerEvent) {
        if !self.released && matches!(event, PointerEvent::Move | PointerEvent::Release) {
            self.x = x;
            self.released = matches!(event, PointerEvent::Release);
        }
    }

    // Each dispatch is verified against the following PPU snapshot. Never
    // retry a rejected edit or forward a direction to an unrelated component.
    fn poll(&mut self, layout: &Layout) -> Option<Action> {
        let slider = layout.sliders.iter().find(|s| {
            s.component == self.slider.component
                && s.row == self.row()
                && s.last == self.slider.last
        })?;
        if layout.selected != slider.component {
            if matches!(self.phase, Phase::Start)
                && layout.selected != slider.row
                && layout.editing().is_none()
            {
                self.phase = Phase::Focusing;
                return Some(Action::Focus {
                    directory: layout.directory,
                    component: slider.row,
                });
            }
            if matches!(self.phase, Phase::Start | Phase::Focusing) && layout.selected == slider.row
            {
                self.phase = Phase::Opening;
                return Some(Action::Confirm);
            }
            return None;
        }
        // Release between pad edges. The native component_scroll handler
        // applies each change to the live mix and owns the undo value.
        if matches!(self.phase, Phase::Opening | Phase::Stepping(_)) {
            if let Phase::Stepping(expected) = self.phase
                && slider.current != expected
            {
                return None;
            }
            self.phase = Phase::Editing;
            return Some(Action::None);
        }
        let target = ((self.x - self.offset - slider.start) / slider.spacing())
            .round()
            .clamp(0., slider.last as f32) as u32;
        match target.cmp(&slider.current) {
            std::cmp::Ordering::Less => {
                self.phase = Phase::Stepping(slider.current - 1);
                Some(Action::StepLeft)
            }
            std::cmp::Ordering::Greater => {
                self.phase = Phase::Stepping(slider.current + 1);
                Some(Action::StepRight)
            }
            std::cmp::Ordering::Equal if self.released => {
                self.phase = Phase::Closing;
                Some(Action::Confirm)
            }
            std::cmp::Ordering::Equal => Some(Action::None),
        }
    }
}

// Keep at most the latest follow-up gesture while the first editor is
// committing. A second press must never interrupt a pending button release.
#[derive(Default)]
pub(super) struct SliderInput {
    active: Option<Drag>,
    queued: Option<Drag>,
}

impl SliderInput {
    pub fn row(&self) -> Option<u32> {
        self.active.as_ref().map(Drag::row)
    }

    pub fn event(&mut self, layout: &Layout, point: [f32; 2], event: &PointerEvent) -> bool {
        if matches!(event, PointerEvent::Press) {
            if self.active.is_some() {
                self.queued = layout
                    .sliders
                    .iter()
                    .find(|s| s.contains(point))
                    .map(|s| s.grab(point[0]));
            } else {
                self.active = layout.slider_at(point).map(|s| s.grab(point[0]));
            }
        }
        let Some(drag) = self.queued.as_mut().or(self.active.as_mut()) else {
            return false;
        };
        drag.update(point[0], event);
        true
    }

    pub fn poll(&mut self, layout: &Layout) -> Option<Action> {
        let active = self.active.as_mut()?;
        if matches!(active.phase, Phase::Closing) {
            if layout.selected != active.row() {
                return None;
            }
            self.active = self.queued.take();
            return Some(Action::None);
        }
        active.poll(layout)
    }
}
