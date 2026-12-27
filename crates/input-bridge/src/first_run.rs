//! The local player is configured inside the initial autosave dialog.
//! Only an explicit, successfully persisted confirmation completes setup.
#[allow(unsafe_code)]
mod bridge;
mod form;
mod page;
mod profile;
#[cfg(test)]
mod tests;

use crate::local_lobby::{Observation, PORT_COUNT};
use crate::menu::Bounds;
pub(crate) use form::Control;
use form::Notice;
pub(crate) use form::View;
use input_prompts::controls::Button;
use profile::{Language, PATH, SAVED};
use std::{env, io, process::Command};

#[derive(Default)]
pub(crate) struct Setup {
    pending: bool,
    resume: bool,
    screen: Observation,
    form: Option<View>,
    visible: bool,
    targets: Vec<(Control, Bounds)>,
    pressed: Option<Control>,
    held: [u16; PORT_COUNT],
    submit: bool,
}

pub(crate) fn published_name() -> Option<&'static str> {
    profile::PLAYER_NAME.get()?.to_str().ok()
}

impl Setup {
    pub fn boot() -> Self {
        Self {
            pending: PATH.is_some() && SAVED.is_none(),
            resume: SAVED.is_some() && env::var_os("BAND_RESUME_SETUP").is_some(),
            ..Self::default()
        }
    }

    pub fn observe(&mut self, screen: Observation) {
        self.screen = screen;
        if self.pending
            && self.form.is_none()
            && let Observation::Title(symbol) = screen
        {
            self.form = Some(View::new(Language::from_symbol(symbol)));
        }
    }

    pub fn candidate(&self) -> Option<View> {
        self.form
    }

    pub fn present(&mut self, targets: Vec<(Control, Bounds)>) -> bool {
        if let Some(pressed) = self.pressed
            && !targets.iter().any(|(control, _)| *control == pressed)
        {
            self.pressed = None;
        }
        self.targets = targets;
        !std::mem::replace(&mut self.visible, true)
    }

    pub fn hide(&mut self) {
        if let Some(form) = &mut self.form {
            form.hover = None;
        }
        self.visible = false;
        self.targets.clear();
        self.pressed = None;
        self.submit = false;
    }

    pub fn view(&self) -> Option<View> {
        self.form.filter(|_| self.visible)
    }

    pub fn key(&mut self, key: u16) {
        let Some(form) = self.form.as_mut() else {
            return;
        };
        form.hover = None;
        match key {
            8 => form.erase(),
            9 if form.draft.is_none() => {
                form.focus = match form.focus {
                    Control::Language => Control::Name,
                    Control::Name => Control::Save,
                    _ => Control::Language,
                }
            }
            13 if form.draft.is_some() => {
                form.activate(Control::Done);
            }
            13 if form.focus == Control::Name => self.submit |= form.activate(Control::Save),
            13 => self.submit |= form.activate(form.focus),
            27 => {
                form.activate(Control::Cancel);
            }
            37..=40 => {
                let button =
                    [Button::Left, Button::Up, Button::Right, Button::Down][usize::from(key - 37)];
                form.navigate(button as u16);
            }
            _ => {}
        }
    }

    pub fn pointer(&mut self, x: f32, y: f32, event: u32) -> bool {
        if self.view().is_none() {
            return false;
        }
        let Some(form) = self.form.as_mut() else {
            return false;
        };
        let target = self
            .targets
            .iter()
            .find_map(|&(control, bounds)| bounds.contains([x, y]).then_some(control));
        form.hover = target;
        match event {
            0 => {}
            1 => self.pressed = target,
            2 => {
                if let Some(control) = self.pressed.take()
                    && target == Some(control)
                {
                    self.submit |= form.activate(control);
                }
            }
            _ => {
                self.pressed = None;
                form.hover = None;
            }
        }
        true
    }

    pub fn controller(&mut self, port: usize, buttons: u16) -> bool {
        let edge = buttons & !std::mem::replace(&mut self.held[port], buttons);
        if self.view().is_none() {
            return false;
        }
        if edge != 0
            && let Some(form) = &mut self.form
        {
            self.submit |= form.navigate(edge);
        }
        true
    }

    fn fail(&mut self, notice: Notice) {
        self.submit = false;
        if let Some(form) = &mut self.form {
            form.notice = Some(notice);
        }
    }

    // A language change requires rebuilding the guest locale at boot. Only
    // the replacement process skips the movie. Ordinary launches keep it.
    fn resume_report(&mut self) -> Option<u16> {
        if !self.resume {
            return None;
        }
        match self.screen {
            Observation::Intro => Some(Button::Start as u16),
            Observation::Title(_) => {
                self.resume = false;
                Some(Button::Start as u16)
            }
            Observation::Transition | Observation::Unavailable => Some(0),
            _ => None,
        }
    }
}

pub(crate) fn desktop_report() -> Option<u16> {
    let view = {
        let mut input = crate::state();
        let setup = &mut input.setup;
        if let Some(report) = setup.resume_report() {
            return Some(report);
        }
        let view = setup.view()?;
        if !std::mem::take(&mut setup.submit) {
            return Some(0);
        }
        view
    };
    let profile = view.profile();
    if let Some(path) = PATH.as_deref()
        && let Err(error) = profile.save(path)
    {
        eprintln!("[profile] Cannot save {}: {error}", path.display());
        crate::state().setup.fail(Notice::WriteFailed);
        return Some(0);
    }
    if view.original != view.language
        && let Err(error) = relaunch()
    {
        eprintln!("[profile] Cannot reload the game language: {error}");
        crate::state().setup.fail(Notice::RestartFailed);
        return Some(0);
    }
    profile.publish_name();
    let mut input = crate::state();
    input.setup = Setup::default();
    input.controls.clear_desktop();
    Some(0)
}

fn relaunch() -> io::Result<()> {
    let mut command = Command::new(env::current_exe()?);
    command
        .args(env::args_os().skip(1))
        .env("BAND_RESUME_SETUP", "1");
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        Err(command.exec())
    }
    #[cfg(not(unix))]
    {
        command.spawn()?;
        std::process::exit(0)
    }
}
