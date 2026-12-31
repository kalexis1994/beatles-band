//! The editor follows a live SDL instance. Only a confirmed mapping is
//! shared with other units of the same model.
use super::{Cue, Item, Navigation, Tab};
use crate::{
    gamepads::guitar_setup::{self, COUNT, Device, Progress, Session},
    ui_locale::Labels,
};
use std::time::{Duration, Instant};

const PAGE: usize = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuitarControl {
    Device(u32),
    More,
    Learn,
    Skip(usize),
    Save,
    Remove,
    ConfirmRemove,
    Cancel,
}

#[derive(Clone, Copy)]
pub enum Notice {
    Saved,
    Failed,
    Unavailable,
    Disconnected,
}

#[derive(Default)]
pub struct Editor {
    pub devices: Vec<Device>,
    selected: Option<u32>,
    first: usize,
    scanned: Option<Instant>,
    session: Option<Session>,
    pub progress: Option<Progress>,
    pub notice: Option<Notice>,
    pub removing: bool,
    pending: Option<GuitarControl>,
}

impl Editor {
    pub fn active(&self) -> bool {
        self.selected.is_some()
    }
    pub fn current(&self) -> Option<&Device> {
        self.devices.iter().find(|d| Some(d.id) == self.selected)
    }

    pub fn capturing(&self, instance: Option<u32>) -> bool {
        self.selected == instance && self.progress.is_some_and(|p| p.step < COUNT)
    }

    fn update_devices(&mut self, devices: Vec<Device>) {
        self.devices = devices;
        if self.first >= self.devices.len() {
            self.first = 0;
        }
        if self.active() && self.current().is_none() {
            self.reset();
            self.selected = None;
            self.notice = Some(Notice::Disconnected);
        }
    }

    fn reset(&mut self) {
        self.session = None;
        self.progress = None;
        self.removing = false;
        self.pending = None;
        self.notice = None;
    }

    pub(super) fn rows(&self, labels: &Labels, rows: &mut Vec<(Item, String)>) {
        use GuitarControl::*;
        let mut add = |control, text: &str| rows.push((Item::Guitar(control), text.to_owned()));
        if let Some(device) = self.current() {
            if self.removing {
                add(ConfirmRemove, &labels.pc_guitar_remove);
            } else if let Some(progress) = self.progress {
                if progress.step == COUNT {
                    add(Save, &labels.pc_apply_profile);
                    add(Learn, &labels.pc_guitar_again);
                } else if progress.can_skip() {
                    add(Skip(progress.step), &labels.pc_guitar_skip);
                }
            } else {
                add(Learn, &labels.pc_midi_assign);
                if device.configured {
                    add(Remove, &labels.pc_guitar_remove);
                }
            }
            add(
                Cancel,
                if self.progress.is_some() || self.removing {
                    &labels.pc_cancel_capture
                } else {
                    &labels.pc_midi_back
                },
            );
        } else {
            for (i, device) in self.devices.iter().enumerate().skip(self.first).take(PAGE) {
                add(Device(device.id), &format!("{}   {}", i + 1, device.name));
            }
            if self.devices.len() > PAGE {
                add(More, &labels.pc_more);
            }
        }
    }
}

impl Navigation {
    pub(super) fn back_guitar(&mut self) {
        let editor = &mut self.guitars;
        if editor.progress.is_some() || editor.removing {
            editor.reset();
            self.selected = Some(Item::Guitar(GuitarControl::Learn));
        } else {
            self.selected = editor
                .selected
                .take()
                .map(|id| Item::Guitar(GuitarControl::Device(id)));
            editor.reset();
        }
    }

    pub(super) fn activate_guitar(&mut self, control: GuitarControl) {
        use GuitarControl::*;
        let editor = &mut self.guitars;
        match control {
            Device(id) if editor.devices.iter().any(|d| d.id == id) => {
                editor.reset();
                editor.selected = Some(id);
                self.selected = Some(Item::Guitar(Learn));
            }
            More => {
                editor.first += PAGE;
                if editor.first >= editor.devices.len() {
                    editor.first = 0;
                }
                self.selected = editor
                    .devices
                    .get(editor.first)
                    .map(|device| Item::Guitar(Device(device.id)));
            }
            Learn => {
                let Some(id) = editor.selected else {
                    return;
                };
                editor.reset();
                let Some(session) = Session::begin(id) else {
                    editor.notice = Some(Notice::Unavailable);
                    return;
                };
                editor.progress = session.progress();
                editor.session = Some(session);
                self.selected = Some(Item::Guitar(Cancel));
            }
            Skip(step) => {
                if let Some(session) = &editor.session {
                    session.skip(step);
                }
            }
            Remove if editor.current().is_some_and(|d| d.configured) => {
                editor.notice = None;
                editor.removing = true;
                self.selected = Some(Item::Guitar(Cancel));
            }
            ConfirmRemove if editor.removing => editor.pending = Some(ConfirmRemove),
            Save if editor.progress.is_some_and(|p| p.step == COUNT) => editor.pending = Some(Save),
            Cancel => self.back_guitar(),
            _ => {}
        }
    }

    /// Run outside the shared input lock, before composing the next page.
    pub fn sync_guitars(&mut self) {
        use GuitarControl::*;
        if self.tab != Tab::Guitar || !self.in_settings() || self.in_audio() || self.in_display() {
            if self.guitars.active() {
                self.guitars = Editor::default();
            }
            return;
        }
        let editor = &mut self.guitars;
        let now = Instant::now();
        if editor
            .scanned
            .is_none_or(|last| now.duration_since(last) >= Duration::from_millis(300))
        {
            editor.update_devices(guitar_setup::devices());
            editor.scanned = Some(now);
        }
        if let Some(session) = &editor.session {
            let Some(progress) = session.progress() else {
                editor.reset();
                editor.notice = Some(Notice::Disconnected);
                editor.selected = None;
                editor.scanned = None;
                self.selected = Some(Item::Tab(Tab::Guitar));
                return;
            };
            if editor
                .progress
                .is_none_or(|before| before.step != progress.step)
            {
                self.pending_cue = Some(Cue::Select);
                self.selected = Some(Item::Guitar(if progress.step == COUNT {
                    Save
                } else if progress.can_skip() {
                    Skip(progress.step)
                } else {
                    Cancel
                }));
            }
            editor.progress = Some(progress);
        }
        if let Some(change) = editor.pending.take()
            && let Some(id) = editor.selected
        {
            let mapping = if change == Save {
                editor.progress
            } else {
                None
            };
            match guitar_setup::save(id, mapping) {
                Ok(()) => {
                    editor.reset();
                    editor.update_devices(guitar_setup::devices());
                    editor.notice = Some(Notice::Saved);
                    self.selected = Some(Item::Guitar(Learn));
                }
                Err(error) => {
                    eprintln!("[guitar] Cannot update mapping: {error}");
                    editor.notice = Some(Notice::Failed);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::tap;
    use super::*;
    use crate::Input;
    use input_prompts::controls::Button;

    fn device(id: u32) -> Device {
        Device {
            id,
            name: format!("Guitar {id}"),
            configured: true,
        }
    }

    #[test]
    fn capture_swallows_the_selected_pad_and_escape_discards_the_draft() {
        let mut input = Input::default();
        input.lobby.profiles.connect(1, 42, "physical");
        let mut nav = Navigation::default();
        nav.open(Tab::Midi);
        tap(&mut nav, &mut input, Button::Right);
        assert_eq!(nav.tab, Tab::Guitar);
        nav.guitars.update_devices(vec![device(42)]);
        tap(&mut nav, &mut input, Button::Down);
        tap(&mut nav, &mut input, Button::Cross);
        assert_eq!(nav.selected, Some(Item::Guitar(GuitarControl::Learn)));
        nav.guitars.progress = Some(Progress::default());
        nav.selected = Some(Item::Guitar(GuitarControl::Cancel));
        tap(&mut nav, &mut input, Button::Circle);
        assert!(nav.guitars.progress.is_some());
        let items: Vec<_> = nav.rows(&input).into_iter().map(|row| row.0).collect();
        assert!(nav.route(&mut input, 0, Button::Circle as u16, true, &items));
        assert!(nav.guitars.progress.is_none());
        assert_eq!(nav.selected, Some(Item::Guitar(GuitarControl::Learn)));
        assert!(nav.guitars.current().unwrap().configured);
    }

    #[test]
    fn replacement_never_inherits_a_draft_or_pending_deletion() {
        let mut editor = Editor {
            selected: Some(42),
            progress: Some(Progress::default()),
            pending: Some(GuitarControl::ConfirmRemove),
            ..Default::default()
        };
        editor.update_devices(vec![device(43)]);
        assert!(!editor.active());
        assert!(editor.progress.is_none() && editor.pending.is_none());
        assert!(matches!(editor.notice, Some(Notice::Disconnected)));
    }
}
