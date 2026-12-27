//! The first autosave acknowledgement owns the floral frame, transitions
//! and help bar. Keep its actual controls intact for the acknowledgement.
use super::native_button::{NativeButton, set_caption};
use super::stage::{BUTTON, Directory, LABEL, Property};
use super::{Camera, Memory, PANEL_DIRECTORY, active_screen, projection::scalar, word};
use crate::{
    first_run::{self, Control, View},
    menu::{Bounds, Cue, dispatch::Guest},
    state,
};
use std::cell::RefCell;

const SAVE_SCREEN: u32 = 0x00ab_c8b0;
const AUTOSAVE_NOTICE: u32 = 0x39;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Binding {
    screen: u32,
    directory: u32,
    source: u32,
    parent: u32,
    username: u32,
    message: u32,
    camera: u32,
}

impl Binding {
    pub(super) fn read(memory: &Memory<'_>) -> Option<Self> {
        let (ui, screen, current) = active_screen(memory)?;
        if word(&current, 0)? != SAVE_SCREEN
            || memory.read::<12>(word(&current, 0x18)?)? != *b"save_screen\0"
            || word(&memory.read::<0x44>(screen)?, 0x40)? != AUTOSAVE_NOTICE
        {
            return None;
        }
        let panel = memory.read::<48>(word(&current, 0x30)?)?;
        let directory = word(&panel, 4)?;
        let dir = memory.read::<0x204>(directory)?;
        if word(&dir, 0)? != PANEL_DIRECTORY || word(&panel, 0x24)? != 1 {
            return None;
        }
        let components = Directory::read(memory, directory)?;
        let source = components.component(memory, "option1.btn", BUTTON)?.base;
        let username = components.component(memory, "username.lbl", LABEL)?.base;
        let message = components.component(memory, "msg.lbl", LABEL)?.base;
        for base in [source, username, message] {
            if memory.read::<1>(base.checked_add(4)?)? != [1] {
                return None;
            }
        }
        let button = memory.read::<0x104>(source)?;
        let parent = word(&button, 0x4c)?;
        if word(&dir, 0x1f4)? != source || word(&button, 0x100)? != 1 || parent == 0 {
            return None;
        }
        let camera = match word(&dir, 0x200)? {
            0 => word(&ui, 0x34)?,
            other => other,
        };
        Some(Self {
            screen,
            directory,
            source,
            parent,
            username,
            message,
            camera,
        })
    }
}

#[derive(Default)]
struct Scene {
    buttons: Vec<NativeButton>,
    actions: Vec<Option<Control>>,
    previous: Option<View>,
}

impl Scene {
    fn compose(
        &mut self,
        memory: &Memory<'_>,
        guest: &impl Guest,
        binding: Binding,
        view: View,
    ) -> Option<Vec<(Control, Bounds)>> {
        let source = memory.read::<0x1b0>(binding.source)?;
        let x = scalar(&source, 0x90)?;
        let z = scalar(&source, 0x98)?;
        let pitch = scalar(&source, 0x18c)?;
        if !(1.0..=128.0).contains(&pitch) {
            return None;
        }
        let camera = Camera::read(memory, binding.camera)?;
        let mut targets = Vec::new();
        if self.previous != Some(view) {
            let lines = view.lines();
            for (index, line) in lines.iter().enumerate() {
                if index == self.buttons.len() {
                    self.buttons
                        .push(NativeButton::create(guest, binding.source)?);
                }
                let button = &mut self.buttons[index];
                button.read(memory, binding.parent)?;
                let width = if line.action == Some(Control::Name) {
                    pitch * 8.7
                } else {
                    scalar(&source, 0x1ac)?
                };
                button.mixed_case(guest, width)?;
                button.prepare(
                    guest,
                    &line.text,
                    x + pitch * line.column,
                    z + pitch * line.row,
                    line.focused,
                )?;
            }
            self.actions = lines.iter().map(|line| line.action).collect();
            if let Some(old) = self.previous
                && old.selection() != view.selection()
            {
                Cue::Focus.play(guest);
            }
            self.previous = Some(view);
        }
        for (&control, button) in self.actions.iter().zip(&self.buttons) {
            let Some(action) = control else { continue };
            let bytes = button.read(memory, binding.parent)?;
            if bytes[0xe0] == 0
                && let Some(target) = camera.target(memory, button.base, &bytes)
            {
                targets.push((action, target.bounds));
            }
        }
        Some(targets)
    }
}

thread_local! { static ACTIVE: RefCell<Option<(Binding,Scene)>> = const { RefCell::new(None) }; }

fn close(active: &mut Option<(Binding, Scene)>, guest: &impl Guest) {
    if let Some((_, scene)) = active.take() {
        state().setup.hide();
        for button in scene.buttons {
            button.release(guest);
        }
    }
}

pub(in crate::menu) fn update(memory: &Memory<'_>, guest: &impl Guest) {
    let candidate = state().setup.candidate();
    ACTIVE.with(|cell| {
        let Ok(mut active) = cell.try_borrow_mut() else {
            return;
        };
        if active.is_none() && candidate.is_none() {
            return;
        }
        let binding = Binding::read(memory);
        if active.as_ref().map(|(b, _)| *b) != binding {
            close(&mut active, guest);
        }
        let Some(binding) = binding else { return };
        let Some(view) = candidate else {
            // The guest populated this label during the initial save search.
            if let Some(name) = first_run::published_name()
                && set_caption(guest, binding.username, name).is_none()
            {
                eprintln!("[profile] Cannot refresh the autosave username");
            }
            close(&mut active, guest);
            return;
        };
        let (_, scene) = active.get_or_insert_with(|| (binding, Scene::default()));
        let Some(targets) = scene.compose(memory, guest, binding, view) else {
            static WARN: std::sync::Once = std::sync::Once::new();
            WARN.call_once(|| {
                eprintln!("[profile] Cannot create native buttons, keeping the autosave notice")
            });
            close(&mut active, guest);
            return;
        };
        let mut input = state();
        if input.setup.present(targets) {
            input.controls.clear_desktop();
            input.menu.cancel();
            eprintln!("[profile] Opened native profile dialog");
        }
    });
}

pub(in crate::menu) fn draw(button: u32, guest: &impl Guest) -> bool {
    ACTIVE.with(|cell| {
        cell.try_borrow().is_ok_and(|active| {
            active.as_ref().is_some_and(|(binding, scene)| {
                binding.source == button
                    && guest.word(button + 0x214) == Some(binding.directory)
                    && scene
                        .buttons
                        .iter()
                        .take(scene.actions.len())
                        .all(|b| b.draw(guest))
            })
        })
    })
}

// PanelDir draws both labels directly. Limit visibility changes to this
// traversal and match both handles again before restoring them.
pub(in crate::menu) fn captions(
    memory: &Memory<'_>,
    directory: u32,
    restore: u64,
    write: impl Fn(Property) -> bool,
) -> Option<u64> {
    let binding = ACTIVE.with(|cell| cell.try_borrow().ok()?.as_ref().map(|(b, _)| *b))?;
    if binding.directory != directory {
        return None;
    }
    binding.captions(memory, restore, write)
}

impl Binding {
    pub(super) fn captions(
        self,
        memory: &Memory<'_>,
        restore: u64,
        write: impl Fn(Property) -> bool,
    ) -> Option<u64> {
        let token = (u64::from(self.username) << 32) | u64::from(self.message);
        if restore != 0 && restore != token {
            return None;
        }
        let current = u8::from(restore == 0);
        let next = 1 - current;
        for label in [self.username, self.message] {
            let bytes = memory.read::<0x258>(label)?;
            if word(&bytes, 0)? != LABEL
                || word(&bytes, 0x254)? != self.directory
                || bytes[4] != current
            {
                return None;
            }
        }
        let show = |label: u32, value| write(Property::new(label + 4, &[value]));
        if !show(self.username, next) {
            return None;
        }
        if !show(self.message, next) {
            show(self.username, current);
            return None;
        }
        Some(token)
    }
}
