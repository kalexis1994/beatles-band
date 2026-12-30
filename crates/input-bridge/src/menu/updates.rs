//! Settings and the notification share one live update session.
mod artwork;
mod worker;
use super::{Action, Cue, Layout, dispatch::Guest, layout::ScreenKind};
use crate::state;
use desktop_updates::Offer;
use input_prompts::controls::Button;
use std::{
    sync::mpsc::{Receiver, TryRecvError},
    time::{Duration, Instant},
};
use worker::{Request, ResultState};

const CHECK: u32 = 0xffa2_0001;
const DOWNLOAD: u32 = 0xffa2_0002;
const RESTART: u32 = 0xffa2_0003;
const BACK: u32 = 0xffa2_0004;
const CHECK_INTERVAL: Duration = Duration::from_secs(15 * 60);
const RETRY_INTERVAL: Duration = Duration::from_secs(60);
const TOAST_DURATION: Duration = Duration::from_secs(9);

#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Phase {
    #[default]
    Idle,
    Checking,
    Current,
    Available,
    Downloading,
    Ready,
    Restarting,
    Failed,
}
#[derive(Clone, PartialEq, Eq)]
pub(crate) enum View {
    Page {
        primary: Option<u32>,
        phase: Phase,
        offer: Option<Offer>,
        selected: u32,
    },
    Toast {
        version: String,
        step: u8,
        hover: bool,
        ready: bool,
    },
}
#[derive(Default)]
pub(crate) struct Updates {
    task: Option<Receiver<ResultState>>,
    phase: Phase,
    next_check: Option<Instant>,
    offer: Option<Offer>,
    exit: bool,
    owner: Option<(u32, u32)>,
    opened: bool,
    back: bool,
    previous: [u16; 4],
    consumed: [u16; 4],
    notified: Option<String>,
    toast_since: Option<Instant>,
    toast_step: u8,
    hover: bool,
    pressed: bool,
}

impl Updates {
    pub(crate) fn open(&mut self) {
        self.opened = true;
        self.back = false;
        self.hide_toast();
        self.notified = self.offer.as_ref().map(|o| o.version.clone());
    }

    fn hide_toast(&mut self) {
        self.toast_since = None;
        self.toast_step = 0;
        self.hover = false;
        self.pressed = false;
    }

    fn primary(&self) -> Option<u32> {
        match self.phase {
            Phase::Available | Phase::Ready
                if self.offer.as_ref().is_some_and(|o| !o.installed) =>
            {
                Some(CHECK)
            }
            Phase::Available => Some(DOWNLOAD),
            Phase::Ready => Some(RESTART),
            Phase::Current | Phase::Failed => Some(CHECK),
            _ => None,
        }
    }
    fn selected(&self) -> u32 {
        self.primary().filter(|_| !self.back).unwrap_or(BACK)
    }
    fn launch(&mut self, request: Request) {
        if self.task.is_some() {
            return;
        }
        self.phase = match request {
            Request::Check => Phase::Checking,
            Request::Download(_) => Phase::Downloading,
            Request::Restart(_) => Phase::Restarting,
        };
        self.next_check = None;
        self.task = worker::start(request);
        if self.task.is_none() {
            self.finish(ResultState::Failed, Instant::now());
        }
    }

    fn finish(&mut self, result: ResultState, now: Instant) {
        self.task = None;
        // Only metadata checks may retry without explicit user input.
        self.next_check = match &result {
            ResultState::Checked(None) => Some(now + CHECK_INTERVAL),
            ResultState::Failed if self.phase == Phase::Checking => Some(now + RETRY_INTERVAL),
            _ => None,
        };
        match result {
            ResultState::Checked(offer) => {
                self.phase = match &offer {
                    Some(o) if o.ready => Phase::Ready,
                    Some(_) => Phase::Available,
                    None => Phase::Current,
                };
                if self.opened {
                    self.notified = offer.as_ref().map(|o| o.version.clone())
                }
                self.offer = offer;
            }
            ResultState::Failed => self.phase = Phase::Failed,
            ResultState::Exit => self.exit = true,
        }
    }

    fn check_due(&self, now: Instant) -> bool {
        self.phase == Phase::Idle || self.next_check.is_some_and(|deadline| now >= deadline)
    }

    fn poll(&mut self, now: Instant) {
        if let Some(task) = &self.task {
            match task.try_recv() {
                Ok(result) => self.finish(result, now),
                Err(TryRecvError::Disconnected) => self.finish(ResultState::Failed, now),
                Err(TryRecvError::Empty) => {}
            }
        }
    }
    fn show(&mut self, layout: &mut Layout, eligible: bool, now: Instant) {
        self.poll(now);
        let screen = (layout.screen, layout.directory);
        if !eligible || self.owner.is_some_and(|owner| owner != screen) {
            self.hide_toast();
            self.opened = false;
            self.owner = None;
            return;
        }
        if cfg!(windows) && self.check_due(now) {
            self.launch(Request::Check);
        }
        if self.opened {
            self.owner = Some(screen);
            layout.rows = self.controls().map(|c| c.target()).collect();
            layout.prompts.clear();
            layout.selected = self.selected();
            return;
        }
        let Some(offer) = &self.offer else { return };
        if !matches!(self.phase, Phase::Ready | Phase::Available) {
            return;
        }
        if self.notified.as_ref() != Some(&offer.version) && self.toast_since.is_none() {
            self.toast_since = Some(now);
        }
        if let Some(start) = self.toast_since {
            let elapsed = now.saturating_duration_since(start);
            if elapsed >= TOAST_DURATION {
                // A transitional layout can disappear before even one visible
                // frame. Count only a full presentation or an opened page.
                self.notified = Some(offer.version.clone());
                self.hide_toast();
                return;
            }
            let t = elapsed.min(TOAST_DURATION - elapsed).as_secs_f32() / 0.32;
            self.toast_step = (12. * (1. - (1. - t.min(1.)).powi(3))).round() as u8;
        }
    }

    pub(crate) fn view(&self) -> Option<View> {
        if self.opened {
            return Some(View::Page {
                primary: self.primary(),
                phase: self.phase,
                offer: self.offer.clone(),
                selected: self.selected(),
            });
        }
        if self.toast_step == 0 {
            return None;
        }
        let offer = self.offer.as_ref()?;
        Some(View::Toast {
            step: self.toast_step,
            version: offer.version.clone(),
            hover: self.hover,
            ready: offer.ready,
        })
    }

    pub(crate) fn toast_pointer(&mut self, point: [f32; 2], event: u32) -> bool {
        if self.toast_step == 0 {
            return false;
        }
        self.hover = event <= 2
            && artwork::toast(self.toast_step)
                .target()
                .bounds
                .contains(point);
        let handled = self.pressed || self.hover;
        match event {
            1 => self.pressed = self.hover,
            2 if self.pressed && self.hover => self.open(),
            2.. => self.pressed = false,
            _ => {}
        }
        handled
    }
    fn activate(&mut self, id: u32) -> Option<Cue> {
        if !self.opened || self.phase == Phase::Restarting {
            return None;
        }
        if id == BACK {
            self.opened = false;
            self.owner = None;
            return Some(Cue::Back);
        }
        if Some(id) != self.primary() {
            return None;
        }
        let request = match id {
            CHECK => Request::Check,
            DOWNLOAD => Request::Download(self.offer.as_ref()?.version.clone()),
            RESTART => Request::Restart(self.offer.as_ref()?.version.clone()),
            _ => return None,
        };
        self.launch(request);
        Some(Cue::Select)
    }
    fn input(&mut self, port: usize, buttons: u16) -> (bool, Option<Cue>) {
        let Some(previous) = self.previous.get_mut(port) else {
            return (false, None);
        };
        let edge = buttons & !*previous;
        *previous = buttons;
        self.consumed[port] &= buttons;
        if !self.opened {
            return (self.consumed[port] != 0, None);
        }
        self.consumed[port] |= buttons;
        let cue = if edge & Button::Circle as u16 != 0 {
            self.activate(BACK)
        } else if edge & Button::Cross as u16 != 0 {
            self.activate(self.selected())
        } else if edge
            & (Button::Left as u16 | Button::Right as u16 | Button::Up as u16 | Button::Down as u16)
            != 0
            && self.primary().is_some()
        {
            self.back = !self.back;
            Some(Cue::Focus)
        } else {
            None
        };
        (true, cue)
    }
}

pub(super) fn publish(layout: &mut Layout, menu: bool) {
    let mut input = state();
    let eligible = menu
        && layout.kind == ScreenKind::Menu
        && layout.screen != 0
        && layout.directory != 0
        && layout.player.is_some()
        && !layout.rows.is_empty()
        && layout.list.is_none()
        && layout.sliders.is_empty()
        && input.song_dialog.is_none()
        && input.setup.field().is_none();
    input.updates.show(layout, eligible, Instant::now());
}
pub(super) fn route(port: usize, buttons: u16, guest: &impl Guest) -> bool {
    let (handled, cue) = state().updates.input(port, buttons);
    if let Some(cue) = cue {
        cue.play(guest)
    }
    handled
}
pub(super) fn pointer(action: &Action, guest: &impl Guest) -> bool {
    let id = match *action {
        Action::Focus { component, .. } | Action::Activate { component, .. } => component,
        _ => 0,
    };
    let cue = {
        let mut input = state();
        let updates = &mut input.updates;
        if !updates.opened {
            return (CHECK..=BACK).contains(&id);
        }
        match *action {
            Action::Focus { directory, .. }
                if updates.owner.is_some_and(|o| o.1 == directory)
                    && (id == BACK || updates.primary() == Some(id))
                    && id != updates.selected() =>
            {
                updates.back = id == BACK;
                Some(Cue::Focus)
            }
            Action::Activate { .. } if updates.selected() == id => updates.activate(id),
            Action::Back => updates.activate(BACK),
            _ => None,
        }
    };
    if let Some(cue) = cue {
        cue.play(guest)
    }
    true
}

// SAFETY: unique export polled by the Windows frame thread before presentation.
#[cfg(windows)]
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn band_take_update_restart() -> bool {
    std::mem::take(&mut state().updates.exit)
}

#[cfg(test)]
mod tests;
