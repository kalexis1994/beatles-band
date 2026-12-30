//! Attach the shared profile form to its current native panel.
mod binding;
pub(super) use binding::Binding;
use binding::Host;

use super::native_button::{NativeButton, set_caption};
use super::{Camera, Memory, projection::scalar, stage::Property, word};
use crate::{
    first_run::{self, Control, View},
    menu::{Bounds, Cue, dispatch::Guest},
    state,
};
use std::cell::RefCell;

pub(in crate::menu) fn autosave_notice(memory: &Memory<'_>) -> bool {
    Binding::read(memory).is_some_and(|binding| matches!(binding.host, Host::Autosave { .. }))
}

#[derive(Default)]
struct Scene {
    buttons: Vec<NativeButton>,
    actions: Vec<Option<Control>>,
    projected_arrows: bool,
    previous: Option<View>,
    instrument: Option<NativeButton>,
    original_name: Option<String>,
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
        let mut x = scalar(&source, 0x90)?;
        let mut z = scalar(&source, 0x98)?;
        let pitch = scalar(&source, 0x18c)?;
        if !(1.0..=128.0).contains(&pitch) {
            return None;
        }
        let camera = Camera::read(memory, binding.camera)?;
        let mut targets = Vec::new();
        if view.in_settings() {
            if self.instrument.is_none() {
                self.instrument = Some(NativeButton::create(guest, binding.source)?);
                let instrument = self.instrument.as_mut()?;
                instrument.read(memory, binding.parent)?;
                instrument.prepare(guest, &caption(memory, binding.source)?, x, z, false)?;
                self.original_name = first_run::published_name();
            }
            if let Some(target) = camera.target(memory, binding.source, &source) {
                targets.push((Control::Instrument, target.bounds));
            }
            x += pitch * 1.4;
            z -= pitch * 4.35;
        }
        if self.previous != Some(view) {
            let lines = view.lines();
            for (index, line) in lines.iter().enumerate() {
                if index == self.buttons.len() {
                    self.buttons
                        .push(NativeButton::create(guest, binding.source)?);
                }
                let button = &mut self.buttons[index];
                button.read(memory, binding.parent)?;
                let caption = matches!(line.action, Some(Control::Language | Control::Name));
                let width = if line.action == Some(Control::NameValue) {
                    pitch * 8.7
                } else if view.in_settings() && !caption {
                    pitch * 27.
                } else {
                    scalar(&source, 0x1ac)?
                };
                button.mixed_case(guest, width)?;
                let mut column = line.column;
                if view.in_settings() {
                    if caption {
                        column = -1.4;
                    } else {
                        if !guest.initialize(button.base + 0x190, &0x22u32.to_be_bytes()) {
                            return None;
                        }
                        column *= 0.9;
                    }
                }
                button.prepare(
                    guest,
                    &line.text,
                    x + pitch * column,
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
                let bounds = if action == Control::NameValue {
                    let half_width = scalar(&bytes, 0x1ac)? / 2.;
                    let [left, right] = camera.track(&bytes, [-half_width, half_width])?;
                    let center = target.bounds.center_y();
                    let half_height = target.bounds.height() * 0.61;
                    Bounds::between(
                        [left[0], center - half_height],
                        [right[0], center + half_height],
                    )
                } else {
                    target.bounds
                };
                targets.push((action, bounds));
            }
        }
        self.projected_arrows = [Control::Previous, Control::Next]
            .iter()
            .all(|action| targets.iter().any(|(control, _)| control == action));
        Some(targets)
    }
}

thread_local! { static ACTIVE: RefCell<Option<(Binding,Scene)>> = const { RefCell::new(None) }; }

fn close(active: &mut Option<(Binding, Scene)>, guest: &impl Guest) {
    if let Some((_, scene)) = active.take() {
        state().setup.hide();
        for button in scene.buttons.into_iter().chain(scene.instrument) {
            button.release(guest);
        }
    }
}

fn caption(memory: &Memory<'_>, base: u32) -> Option<String> {
    let bytes = memory.read::<128>(word(&memory.read::<0x160>(base)?, 0x15c)?)?;
    let end = bytes.iter().position(|&b| b == 0)?;
    Some(std::str::from_utf8(&bytes[..end]).ok()?.to_owned())
}

fn refresh_username(memory: &Memory<'_>, guest: &impl Guest, binding: Binding, scene: &Scene) {
    let Some(mut name) = first_run::published_name() else {
        return;
    };
    if matches!(binding.host, Host::Settings { .. }) {
        let Some(text) = caption(memory, binding.username) else {
            return;
        };
        let Some(suffix) = scene
            .original_name
            .as_deref()
            .and_then(|original| text.strip_prefix(original))
        else {
            return;
        };
        name.push_str(suffix);
    }
    if set_caption(guest, binding.username, &name).is_none() {
        eprintln!("[profile] Cannot refresh the player name");
    }
}

pub(in crate::menu) fn update(memory: &Memory<'_>, guest: &impl Guest, screen: u32) {
    ACTIVE.with(|cell| {
        let Ok(mut active) = cell.try_borrow_mut() else {
            return;
        };
        if active.is_none()
            && state().setup.candidate().is_none()
            && (screen == 0 || memory.read::<4>(screen) != Some(0xac3998u32.to_be_bytes()))
        {
            return;
        }
        let binding = Binding::read(memory);
        if active.as_ref().map(|(b, _)| *b) != binding {
            close(&mut active, guest);
        }
        let Some(binding) = binding else { return };
        if let Some((_, scene)) = active.as_ref()
            && state().setup.candidate().is_none()
        {
            refresh_username(memory, guest, binding, scene);
            close(&mut active, guest);
            Cue::Select.play(guest);
        }
        if active.is_none()
            && let Host::Settings { language } = binding.host
            && let Some(name) = first_run::published_name()
        {
            state().setup.open_settings(language, &name);
        }
        let Some(view) = state().setup.candidate() else {
            return;
        };
        if view.in_settings() != matches!(binding.host, Host::Settings { .. }) {
            return;
        }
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
                        .zip(&scene.actions)
                        .all(|(button, action)| {
                            (scene.projected_arrows
                                && matches!(action, Some(Control::Previous | Control::Next)))
                                || button.draw(guest)
                        })
                    && scene.instrument.as_ref().is_none_or(|icon| {
                        scene
                            .previous
                            .is_some_and(|view| view.selection() != Control::Instrument)
                            && icon.draw(guest)
                    })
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
