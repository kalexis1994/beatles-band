//! Boot-only input policy. Never confirm an unknown screen or an attract movie.
use crate::local_lobby::{Observation, PORT_COUNT};
use input_prompts::controls::Button;
use std::time::{Duration, Instant};

mod preferences;
use preferences::Preferences;
pub(crate) use preferences::save_changes;
#[cfg(test)]
mod tests;

#[derive(Default, PartialEq, Eq, Clone, Copy)]
enum Step {
    #[default]
    Loading,
    Logos,
    Movie,
    Title,
    Notice,
    Transition,
    Finished,
}

#[derive(Default)]
pub(crate) struct Sequence {
    pub settings: Preferences,
    pub save_failed: bool,
    changed: bool,
    step: Step,
    skip_media: bool,
    consumed_start: [bool; PORT_COUNT],
    direct_menu: bool,
    last_press: Option<Instant>,
    release: bool,
}

impl Sequence {
    pub fn boot() -> Self {
        let settings = preferences::load();
        let returning = crate::first_run::Setup::has_saved_profile();
        let resume = std::env::var_os("BAND_RESUME_SETUP").is_some();
        Self::new(settings, returning, resume)
    }

    fn new(settings: Preferences, returning: bool, resume: bool) -> Self {
        let direct_menu = returning && (settings.skip_intro || resume);
        Self {
            settings,
            skip_media: direct_menu,
            direct_menu,
            ..Self::default()
        }
    }

    pub fn toggle(&mut self) {
        self.settings.skip_intro = !self.settings.skip_intro;
        self.changed = true;
        self.save_failed = false;
    }

    pub fn skip_once(&mut self) -> bool {
        if !matches!(self.step, Step::Logos | Step::Movie) {
            return false;
        }
        self.skip_media = true;
        true
    }

    pub fn polling_logos(&self) -> bool {
        matches!(self.step, Step::Loading | Step::Logos)
    }

    /// Pad reports contain levels. Keep a consumed Start out of the title
    /// screen until that particular controller releases it.
    pub fn filter_start(&mut self, port: usize, buttons: u16) -> u16 {
        let start = Button::Start as u16;
        if buttons & start == 0 {
            self.consumed_start[port] = false;
        } else if self.consumed_start[port] || self.skip_once() {
            self.consumed_start[port] = true;
            return buttons & !start;
        }
        buttons
    }

    pub fn logos(&mut self, start_pressed: bool) -> bool {
        if !self.polling_logos() {
            return false;
        }
        self.step = Step::Logos;
        self.skip_media |= start_pressed;
        self.skip_media
    }

    pub fn awaiting_notice(&self) -> bool {
        self.direct_menu && self.step != Step::Finished
    }

    pub fn observe(&mut self, screen: Observation, notice: bool) {
        if self.step == Step::Finished {
            return;
        }
        let next = match screen {
            Observation::MainMenu
            | Observation::LocalMenu
            | Observation::Songs
            | Observation::Lobby(_) => Step::Finished,
            Observation::Intro => Step::Movie,
            Observation::Title(_) => Step::Title,
            _ if notice && self.direct_menu => Step::Notice,
            _ if self.polling_logos() => self.step,
            _ => Step::Transition,
        };
        if next != self.step {
            self.last_press = None;
            self.step = next;
        }
    }

    // Emit one edge and a neutral report. The native handler may not be
    // ready on the first poll, so retry only while the same host is validated.
    pub fn report(&mut self, now: Instant) -> Option<u16> {
        if std::mem::take(&mut self.release) {
            return Some(0);
        }
        let button = match self.step {
            Step::Movie if self.skip_media => Button::Start,
            Step::Title if self.direct_menu => Button::Start,
            Step::Notice if self.direct_menu => Button::Cross,
            _ => return None,
        };
        if self
            .last_press
            .is_some_and(|t| now.saturating_duration_since(t) < Duration::from_millis(350))
        {
            return Some(0);
        }
        self.last_press = Some(now);
        self.release = true;
        Some(button as u16)
    }
}
