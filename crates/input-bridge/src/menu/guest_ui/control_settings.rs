//! Extend only the verified Options popup. The native menu retains ownership
//! of all its buttons, including the hidden ones and their navigation links.
mod audio_page;
mod binding;
mod cells;
mod display_confirmation;
mod display_footer;
mod display_page;
#[cfg(windows)]
mod guitar_page;
mod midi_arrows;
mod midi_page;
mod navigation;
mod page;
mod presentation;
mod scroll_fade;
mod tabs;

use super::{Layout, Memory, word};
use super::{native_button::NativeButton, stage::Property};
use crate::{
    menu::{Action, dispatch::Guest},
    state,
};
use binding::Binding;
use navigation::{Item, Navigation};
use presentation::Presentation;
use std::cell::RefCell;

struct Scene {
    binding: Binding,
    nav: Navigation,
    view: Presentation,
}

// Guest objects belong to the polling PPU thread. Both the renderer and
// pad callbacks run there. Never hold the shared input lock across a guest call.
thread_local! {static ACTIVE: RefCell<Option<Scene>> = const { RefCell::new(None) };}

fn close(active: &mut Option<Scene>, guest: &impl Guest, write: &impl Fn(Property) -> bool) {
    if let Some(scene) = active.take() {
        {
            let mut input = state();
            input.keyboard.listening = None;
            input.pad_capture = None;
            input.edit_midi(None);
            input.settings_art = None;
            input.display_art = None;
            if scene.nav.in_display() {
                input
                    .display
                    .decide(crate::display::Decision::Revert, std::time::Instant::now());
            }
            input.microphones.stop_test();
            input.binding_scroll = Default::default();
        }
        scene.view.release(guest, scene.binding, write);
    }
}

pub(in crate::menu) fn update(
    memory: &Memory<'_>,
    guest: &impl Guest,
    layout: &mut Layout,
    write: impl Fn(Property) -> bool,
) {
    ACTIVE.with(|cell| {
        let Ok(mut active) = cell.try_borrow_mut() else {
            return;
        };
        // Flush before replacing the scene, even when Back followed a click.
        if active
            .as_ref()
            .is_some_and(|scene| scene.binding.game_options)
        {
            crate::game_settings::save_changes();
        }
        let binding = Binding::read(memory, layout);
        if active.as_ref().map(|s| s.binding) != binding {
            if binding.is_none()
                && active.as_ref().is_some_and(|scene| {
                    scene.binding.screen == layout.screen
                        && scene.binding.directory == layout.directory
                })
            {
                eprintln!("[options] The active button set changed, restoring native navigation");
            }
            close(&mut active, guest, &write);
        }
        let Some(binding) = binding else { return };
        crate::control_preferences::save_changes();
        let scene = active.get_or_insert_with(|| Scene {
            binding,
            nav: Navigation::default(),
            view: Presentation::new(),
        });
        let native_focus_unchanged = scene.view.native_focus == layout.selected;
        if scene
            .view
            .update(memory, guest, binding, &mut scene.nav, layout, &write)
            .is_none()
        {
            static WARN: std::sync::Once = std::sync::Once::new();
            WARN.call_once(|| {
                eprintln!("[options] Cannot bind control settings, preserving the native menu")
            });
            close(&mut active, guest, &write);
        } else if let Some(cue) = scene.nav.take_cue(native_focus_unchanged) {
            cue.play(guest);
        }
    });
}

pub(in crate::menu) fn draw(component: u32, guest: &impl Guest) -> bool {
    ACTIVE.with(|cell| {
        cell.try_borrow().is_ok_and(|active| {
            active
                .as_ref()
                .is_some_and(|s| s.view.draw(s.binding, component, guest))
        })
    })
}

pub(in crate::menu) fn active_panel() -> Option<u32> {
    ACTIVE.with(|cell| {
        let active = cell.try_borrow().ok()?;
        let scene = active.as_ref()?;
        scene.nav.in_settings().then_some(scene.binding.directory)
    })
}

pub(in crate::menu) fn route(port: usize, buttons: u16, guest: &impl Guest) -> bool {
    ACTIVE.with(|cell| {
        let Ok(mut active) = cell.try_borrow_mut() else {
            return false;
        };
        let Some(scene) = active.as_mut() else {
            return false;
        };
        let last = scene.binding.last();
        let leaving_entry = matches!(scene.nav.selected, Some(Item::Controls | Item::Game(_)));
        let handled = scene.nav.route(
            &mut state(),
            port,
            buttons,
            scene.view.native_focus == last,
            &scene.view.items,
        );
        if handled && leaving_entry && scene.nav.selected.is_none() {
            Action::Focus {
                directory: scene.binding.directory,
                component: last,
            }
            .dispatch(guest);
        }
        handled
    })
}

pub(in crate::menu) fn pointer(action: &Action) -> bool {
    // A stale host cell must never be passed to a guest virtual method.
    let host_only = matches!(
        *action,
        Action::Focus { component, .. } | Action::Activate { component, .. }
            if cells::is_cell(component) || display_page::is_part(component)
    );
    ACTIVE.with(|cell| {
        let Ok(mut active) = cell.try_borrow_mut() else {
            return false;
        };
        let Some(scene) = active.as_mut() else {
            return false;
        };
        match *action {
            Action::Focus {
                directory,
                component,
            } if directory == scene.binding.directory => {
                let item = scene.view.item(component);
                if item.is_some()
                    && let Some((_, column)) = cells::decode(component)
                {
                    scene.nav.column = column;
                }
                if item.is_some() || scene.binding.contains(component) {
                    scene.nav.focus(&mut state(), item);
                    scene.nav.arrow = display_page::is_part(component).then_some(component);
                }
                item.is_some()
            }
            Action::Activate { component, .. } if scene.view.item(component).is_some() => {
                if scene.nav.selected == scene.view.item(component)
                    && cells::decode(component).is_none_or(|(_, column)| column == scene.nav.column)
                {
                    scene.nav.arrow = display_page::is_part(component).then_some(component);
                    scene.nav.activate(&mut state());
                }
                true
            }
            Action::Back => scene.nav.back(&mut state()),
            _ => false,
        }
    }) || host_only
}
