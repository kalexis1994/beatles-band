//! Resolve the same native action during panel transitions and input polling.
use super::super::{
    BAND_UI, BAND_UI_VTABLE, Layout, Memory, PANEL_DIRECTORY, locale, native_button, word,
};
use crate::{menu::dispatch::Guest, state};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Binding {
    pub(super) screen: u32,
    pub(super) directory: u32,
    pub(super) button: u32,
    pub(super) language: [u8; 4],
}

fn is_main_screen(memory: &Memory<'_>, screen: &[u8; 52]) -> bool {
    word(screen, 0) == Some(0xac3440)
        && word(screen, 0x18).and_then(|name| memory.read::<12>(name)) == Some(*b"main_screen\0")
}

fn owns_action(memory: &Memory<'_>, button: &[u8; 0x218], base: u32, directory: u32) -> Option<()> {
    (word(button, 0)? == 0xac7300
        && word(button, 0x1f8)? == 0xac745c
        && word(button, 0x204)? == base.checked_add(0x1f8)?
        && word(button, 0x214)? == directory
        && button[4] == 1
        && memory.read::<12>(word(button, 0x160)?)? == *b"music_store\0")
        .then_some(())
}

pub(super) fn ensure_caption(
    memory: &Memory<'_>,
    guest: &impl Guest,
    base: u32,
    text: &str,
) -> Option<()> {
    let caption = memory.read::<4>(base.checked_add(0x15c)?)?;
    if let Some(bytes) = memory.read::<128>(u32::from_be_bytes(caption))
        && bytes
            .strip_prefix(text.as_bytes())
            .is_some_and(|tail| tail.first() == Some(&0))
    {
        return Some(());
    }
    if crate::local_lobby::trace_enabled() {
        eprintln!("[songs] Setting caption {text} on {base:x}");
    }
    native_button::relabel_action(guest, base, text)
}

pub(super) fn draw_language(memory: &Memory<'_>, base: u32) -> Option<[u8; 4]> {
    let name = u32::from_be_bytes(memory.read(base.checked_add(0x210)?)?);
    if memory.read::<14>(name)? != *b"button_06.btn\0" {
        return None;
    }
    let button = memory.read::<0x218>(base)?;
    let directory = word(&button, 0x214)?;
    owns_action(memory, &button, base, directory)?;
    let ui = memory.read::<124>(BAND_UI)?;
    if word(&ui, 0)? != BAND_UI_VTABLE {
        return None;
    }
    let current = memory.read::<52>(word(&ui, 0x20)?)?;
    if !is_main_screen(memory, &current)
        || word(&memory.read::<8>(word(&current, 0x30)?)?, 4)? != directory
        || u32::from_be_bytes(memory.read(directory)?) != PANEL_DIRECTORY
    {
        return None;
    }
    locale::language(memory)
}

/// DrawShowing can run during a transition before the input layout is usable.
/// Only the caption is prepared here. Routing still requires a stable screen.
pub(in crate::menu) fn prepare_button(
    memory: &Memory<'_>,
    guest: &impl Guest,
    base: u32,
) -> Option<()> {
    let language = draw_language(memory, base)?;
    let labels = state().labels.clone();
    let caption = if labels.source.language == language {
        labels.pc_song_manager.clone()
    } else {
        crate::ui_locale::Labels::new(crate::ui_locale::LocaleSource {
            language,
            ..Default::default()
        })
        .pc_song_manager
    };
    ensure_caption(memory, guest, base, &caption)
}

pub(super) fn binding(memory: &Memory<'_>, layout: &Layout, language: [u8; 4]) -> Option<Binding> {
    let screen = memory.read::<52>(layout.screen)?;
    if !is_main_screen(memory, &screen) {
        return None;
    }
    let mut found = None;
    for row in &layout.rows {
        let button = memory.read::<0x218>(row.id)?;
        if memory.read::<14>(word(&button, 0x210)?)? != *b"button_06.btn\0" {
            continue;
        }
        owns_action(memory, &button, row.id, layout.directory)?;
        if found.is_some() {
            return None;
        }
        found = Some(Binding {
            screen: layout.screen,
            directory: layout.directory,
            button: row.id,
            language,
        });
    }
    found
}
