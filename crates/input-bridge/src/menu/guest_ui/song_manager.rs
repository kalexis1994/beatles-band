//! Replace the main menu's Music Store action only while its native button
//! is bound. The guest owns the row, animation, focus and navigation links.
pub(in crate::menu) mod artwork;
mod dialog;
mod instruments;
mod library;
mod main_menu;
pub(in crate::menu) mod refresh;
#[cfg(test)]
mod tests;

use super::{Layout, Memory};
use crate::{
    menu::{Action, Cue, dispatch::Guest},
    state,
};
pub(crate) use dialog::Dialog;
use dialog::{Choice, Status};
use input_prompts::controls::Button;
use library::{Preview, ResultPage};
pub(in crate::menu) use main_menu::prepare_button;
use main_menu::{Binding, binding, ensure_caption};
use std::{
    cell::RefCell,
    sync::mpsc::{Receiver, TryRecvError},
};

/// Compare identities rather than row order or count. An add followed by
/// removal in the same session leaves the startup catalog unchanged.
fn needs_refresh<'a>(
    installed: impl Iterator<Item = (u32, &'a str)>,
    snapshot: &song_library::quickplay::Report,
) -> bool {
    let keys: std::collections::BTreeSet<_> = installed.collect();
    keys.into_iter()
        .ne(snapshot.keys().map(|(id, key)| (*id, key.as_str())))
}

#[derive(Default)]
struct Manager {
    refresh_required: bool,
    refresh: Option<refresh::Refresh>,
    binding: Option<Binding>,
    focused: bool,
    previous: [u16; 4],
    consumed: [u16; 4],
    pending: Option<Receiver<ResultPage>>,
    preview: Option<Preview>,
    entries: std::sync::Arc<[song_library::Entry]>,
    selected: Choice,
    dialog: Option<Dialog>,
}

thread_local! {static ACTIVE: RefCell<Manager> = RefCell::default();}

impl Manager {
    fn open(&mut self) -> Cue {
        self.selected = Choice::Browse;
        self.dialog = Some(Dialog::notice(Status::Waiting));
        self.pending = Some(library::start(library::catalog));
        Cue::Select
    }

    fn poll(&mut self, guest: &impl Guest) {
        if let Some(refresh) = &mut self.refresh {
            match refresh.poll(guest, &self.entries) {
                refresh::Progress::Pending => return,
                refresh::Progress::Complete(report) => {
                    eprintln!("[songs] Live refresh complete entries={}", report.len());
                    state().quickplay_songs = report;
                    self.refresh_required = false;
                    self.entries = Default::default();
                    self.dialog = None;
                }
                refresh::Progress::RestartRequired => {
                    eprintln!("[songs] Live refresh unavailable, offering restart");
                    self.dialog = Some(Dialog::notice(Status::ConfirmRestart));
                }
            }
            self.refresh = None;
            return;
        }
        let Some(job) = &self.pending else { return };
        let page = match job.try_recv() {
            Ok(page) => page,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => ResultPage::Notice(Status::Storage),
        };
        self.pending = None;
        self.dialog = Some(match page {
            ResultPage::Cancel => self.catalog(),
            ResultPage::Catalog(entries) => {
                self.refresh_required = needs_refresh(
                    entries
                        .iter()
                        .map(|entry| (entry.song().id, entry.song().key.as_str())),
                    &state().quickplay_songs,
                );
                if crate::local_lobby::trace_enabled() {
                    eprintln!(
                        "[songs] Library entries={} refresh_required={}",
                        entries.len(),
                        self.refresh_required
                    );
                }
                self.entries = entries;
                self.catalog()
            }
            ResultPage::Review(preview) => {
                let dialog = Dialog::details(preview.song(), Status::Review);
                self.preview = Some(preview);
                dialog
            }
            ResultPage::Notice(status) => Dialog::notice(status),
        });
    }

    fn catalog(&self) -> Dialog {
        let mut dialog = Dialog::catalog(self.entries.clone(), self.selected);
        dialog.refresh_required = self.refresh_required;
        dialog
    }

    fn installed(&self, index: usize) -> Option<Dialog> {
        use song_library::quickplay::Availability;
        let song = self.entries.get(index)?.song();
        let status = match state().quickplay_songs.get(&(song.id, song.key.clone())) {
            Some(Availability::Published) => Status::Installed,
            Some(Availability::ChartUnavailable) => Status::Unavailable,
            Some(Availability::PreparationFailed) => Status::PreparationFailed,
            None => Status::PendingCheck,
        };
        Some(Dialog::details(song, status))
    }

    fn activate(&mut self, choice: Choice) -> Option<Cue> {
        if self.pending.is_some() || self.refresh.is_some() {
            return None;
        }
        let current = self.dialog.as_ref()?.status;
        let mut cue = Cue::Select;
        self.dialog = match choice {
            Choice::Browse => {
                let title = state().labels.pc_pick_song.to_string();
                self.selected = choice;
                self.pending = Some(library::start(move || library::choose(title)));
                Some(Dialog::notice(Status::Checking))
            }
            Choice::Add => {
                let preview = self.preview.take()?;
                self.pending = Some(library::start(move || preview.add()));
                Some(Dialog::notice(Status::Saving))
            }
            Choice::Song(i) => {
                self.selected = choice;
                self.installed(i)
            }
            Choice::Remove => {
                let Choice::Song(i) = self.selected else {
                    return None;
                };
                Some(Dialog::details(
                    self.entries.get(i)?.song(),
                    Status::ConfirmRemoval,
                ))
            }
            Choice::ConfirmRemoval => {
                if current != Status::ConfirmRemoval {
                    return None;
                }
                let Choice::Song(i) = self.selected else {
                    return None;
                };
                let entries = self.entries.clone();
                self.pending = Some(library::start(move || library::remove(&entries[i])));
                Some(Dialog::notice(Status::Waiting))
            }
            Choice::Next | Choice::Previous => {
                self.dialog.as_mut()?.page(choice == Choice::Next);
                return Some(Cue::Focus);
            }
            Choice::Restart => {
                if current != Status::ConfirmRestart || !self.refresh_required {
                    return None;
                }
                match crate::first_run::relaunch() {
                    Ok(()) => None,
                    Err(error) => {
                        eprintln!("[songs] Cannot restart to refresh Quickplay: {error}");
                        Some(Dialog::notice(Status::RestartFailed))
                    }
                }
            }
            Choice::Later | Choice::Back | Choice::Cancel | Choice::Close => {
                cue = Cue::Back;
                self.preview = None;
                match current {
                    Status::Catalog if self.refresh_required => {
                        self.refresh = Some(refresh::Refresh::Requested);
                        Some(Dialog::notice(Status::Refreshing))
                    }
                    Status::Catalog | Status::ConfirmRestart | Status::RestartFailed => {
                        self.entries = Default::default();
                        None
                    }
                    Status::ConfirmRemoval => {
                        let Choice::Song(i) = self.selected else {
                            return None;
                        };
                        self.installed(i)
                    }
                    _ => Some(self.catalog()),
                }
            }
        };
        Some(cue)
    }

    fn input(&mut self, port: usize, buttons: u16) -> (bool, Option<Cue>) {
        let Some(previous) = self.previous.get_mut(port) else {
            return (false, None);
        };
        let edge = buttons & !*previous;
        *previous = buttons;
        self.consumed[port] &= buttons;
        let confirm = Button::Cross as u16;
        if self.dialog.is_none() {
            if self.focused && edge & confirm != 0 {
                self.consumed[port] |= confirm;
                return (true, Some(self.open()));
            }
            return (self.consumed[port] != 0, None);
        }
        self.consumed[port] |= buttons;
        if self.pending.is_some() || self.refresh.is_some() {
            return (true, None);
        }
        if edge & Button::Circle as u16 != 0 {
            return (true, self.activate(Choice::Cancel));
        }
        if let Some(dialog) = &mut self.dialog {
            let choice = dialog.choice;
            if edge & confirm != 0 {
                return (true, self.activate(choice));
            }
            let vertical = edge & (Button::Up as u16 | Button::Down as u16) != 0;
            if vertical || edge & (Button::Left as u16 | Button::Right as u16) != 0 {
                dialog.navigate(
                    edge & (Button::Down as u16 | Button::Right as u16) != 0,
                    vertical,
                );
                if choice != dialog.choice {
                    return (true, Some(Cue::Focus));
                }
            }
        }
        (true, None)
    }

    fn pointer(&mut self, action: &Action) -> (bool, Option<Cue>) {
        let Some(binding) = self.binding else {
            return (false, None);
        };
        if let Some(dialog) = &mut self.dialog {
            let cue = match *action {
                Action::Focus {
                    component,
                    directory,
                } if directory == binding.directory => dialog
                    .resolve(component)
                    .filter(|choice| *choice != dialog.choice)
                    .map(|choice| {
                        dialog.choice = choice;
                        Cue::Focus
                    }),
                Action::Activate { component, .. }
                    if dialog.resolve(component) == Some(dialog.choice) =>
                {
                    let choice = dialog.choice;
                    self.activate(choice)
                }
                Action::Back => self.activate(Choice::Cancel),
                _ => None,
            };
            return (true, cue);
        }
        if self.focused
            && matches!(*action, Action::Activate { component, .. } if component == binding.button)
        {
            return (true, Some(self.open()));
        }
        (false, None)
    }
}

pub(in crate::menu) fn update(memory: &Memory<'_>, guest: &impl Guest, layout: &mut Layout) {
    ACTIVE.with_borrow_mut(|manager| {
        let labels = state().labels.clone();
        let next = binding(memory, layout, labels.source.language);
        if next != manager.binding {
            if next.is_some() && crate::local_lobby::trace_enabled() {
                eprintln!("[songs] Main menu input ready");
            }
            if let Some(binding) = next
                && ensure_caption(memory, guest, binding.button, &labels.pc_song_manager).is_none()
            {
                eprintln!("[songs] Cannot rename Music Store, preserving native navigation");
                *manager = Manager::default();
                state().song_dialog = None;
                return;
            }
            *manager = Manager {
                binding: next,
                ..Default::default()
            };
            state().song_dialog = None;
        }
        let Some(binding) = manager.binding else {
            return;
        };
        manager.focused = layout.selected == binding.button;
        manager.poll(guest);
        if let Some(dialog) = &mut manager.dialog {
            if dialog.status == Status::Catalog {
                let mut input = state();
                let ticks = input.menu.wheel_delta / 120;
                input.menu.wheel_delta %= 120;
                if ticks != 0 {
                    dialog.page(ticks < 0)
                }
            }
            layout.rows = dialog.targets();
            layout.prompts.clear();
            layout.selected = dialog.choice.id();
        }
        state().song_dialog = manager.dialog.clone();
    });
}

pub(in crate::menu) fn pointer(action: &Action, guest: &impl Guest) -> bool {
    // A delayed click after dismissal must never call a guest method with a host ID.
    let local = matches!(*action, Action::Focus {component,..} | Action::Activate {component,..}
        if Choice::owns(component));
    let (handled, cue) = ACTIVE.with_borrow_mut(|manager| manager.pointer(action));
    if let Some(cue) = cue {
        cue.play(guest)
    }
    handled || local
}

pub(in crate::menu) fn route(port: usize, buttons: u16, guest: &impl Guest) -> bool {
    let (handled, cue) = ACTIVE.with_borrow_mut(|manager| manager.input(port, buttons));
    if let Some(cue) = cue {
        cue.play(guest)
    }
    handled
}
