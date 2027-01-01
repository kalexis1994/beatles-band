//! BLES00532 uses big-endian 32-bit pointers. Read from the pad callback on
//! the PPU thread. Only owned values cross into the shared desktop state.
use super::layout::{Layout, ScreenKind};
mod buttons;
pub(super) mod control_settings;
#[cfg(all(windows, feature = "song-benchmark"))]
pub(super) mod guitar_effects;
pub(super) mod guitar_processor;
mod help_bar;
mod instrument_font;
mod list_slots;
pub(crate) mod live_track;
pub(super) mod lobby;
pub(super) mod locale;
mod native_button;
pub(super) mod performance;
pub(crate) mod pro_drums;
pub(super) mod profile_dialog;
mod projection;
mod sliders;
pub(super) mod song_manager;
mod song_scroll;
pub(super) mod stage;

use projection::Camera;

use super::BAND_UI;
use crate::local_lobby::Observation;
pub(super) const USER_MANAGER: u32 = 0x00bb_e9d8;
pub(super) const PERFORMER_HOOK: u32 = 0x00bc_3578;
pub(super) const SESSION_MANAGER: u32 = 0x00bb_e228;
pub(super) const PAD_TABLE: u32 = 0x00cb_6050;
pub(super) const PAD_TABLE_BYTES: usize = 0x350;
const BAND_UI_VTABLE: u32 = 0x00ab_73d4;
const PANEL_DIRECTORY: u32 = 0x00af_00c8;

pub(super) struct Memory<'a>(pub &'a dyn Fn(u32, &mut [u8]) -> bool);

impl Memory<'_> {
    fn read<const N: usize>(&self, address: u32) -> Option<[u8; N]> {
        address.checked_add(N as u32)?;
        let mut buffer = [0; N];
        (address != 0 && (self.0)(address, &mut buffer)).then_some(buffer)
    }

    fn entries(&self, directory: &[u8]) -> Option<Vec<(u32, u32)>> {
        let slots = word(directory, 8)? as usize;
        if !(1..=1024).contains(&slots) {
            return None;
        }
        let mut table = vec![0; slots * 8];
        let address = word(directory, 4)?;
        if address == 0 || !(self.0)(address, &mut table) {
            return None;
        }
        Some(
            table
                .as_chunks::<8>()
                .0
                .iter()
                .filter_map(|entry| {
                    let name = word(entry, 0)?;
                    let object = word(entry, 4)?;
                    (name != 0 && object != 0).then_some((name, object))
                })
                .collect(),
        )
    }
}

fn word(bytes: &[u8], offset: usize) -> Option<u32> {
    Some(u32::from_be_bytes(
        bytes.get(offset..offset + 4)?.try_into().ok()?,
    ))
}

// The first local player owns desktop input on port zero. Selection messages
// carry its Hmx::Object base, not the start of the BandUser allocation.
fn local_player(memory: &Memory<'_>) -> Option<u32> {
    let manager = memory.read::<60>(u32::from_be_bytes(memory.read(USER_MANAGER)?))?;
    let begin = word(&manager, 0x34)?;
    if word(&manager, 0)? != 0xab3930 || word(&manager, 0x38)?.checked_sub(begin)? < 4 {
        return None;
    }
    let player = u32::from_be_bytes(memory.read(begin)?);
    let user = memory.read::<0x144>(player)?;
    is_local_user(&user, player).then_some(player.checked_add(0x134)?)
}

fn is_local_user(user: &[u8], player: u32) -> bool {
    word(user, 0) == Some(0xab32f4)
        && word(user, 0x134) == Some(0xab3400)
        && player
            .checked_add(0x134)
            .is_some_and(|object| word(user, 0x140) == Some(object))
}

fn screen_kind(memory: &Memory<'_>, screen: &[u8; 52]) -> ScreenKind {
    match word(screen, 0x18).and_then(|address| memory.read::<13>(address)) {
        Some(name) if name.starts_with(b"game_screen\0") => ScreenKind::Gameplay,
        Some(name) if &name == b"pause_screen\0" => ScreenKind::Pause,
        _ => ScreenKind::Menu,
    }
}

fn active_screen(memory: &Memory<'_>) -> Option<([u8; 124], u32, [u8; 52])> {
    let ui = memory.read::<124>(BAND_UI)?;
    // Offset 4 is the transition state. The separate flag at byte 8
    // stays set after a backward transition has already completed.
    if word(&ui, 0)? != BAND_UI_VTABLE
        || word(&ui, 4)? != 0
        || !matches!(word(&ui, 8)?, 0 | 0x0100_0000)
    {
        return None;
    }
    let screen = word(&ui, 0x20)?;
    let current = memory.read::<52>(screen)?;
    Some((ui, screen, current))
}

pub(super) fn snapshot(
    memory: &Memory<'_>,
    count: &dyn Fn(u32) -> Option<u32>,
) -> (
    Option<Layout>,
    Observation,
    Option<crate::performance::Stage>,
) {
    let Some((ui, screen, current)) = active_screen(memory) else {
        return (None, Observation::Transition, None);
    };
    let observation = lobby::observe(memory, screen, &current);
    #[cfg(feature = "song-benchmark")]
    if let Some(bytes) = word(&current, 0x18).and_then(|address| memory.read::<64>(address)) {
        crate::benchmark::screen(screen, &bytes);
    }
    let stage = performance::observe(memory, &current);
    // Quickplay has independent player directories. Never fall back to
    // root focus while membership is changing or the desktop is absent.
    if word(&current, 0) == Some(lobby::QUICKPLAY_DIFFICULTY) {
        return (None, observation, stage);
    }
    (
        layout(memory, count, ui, screen, current),
        observation,
        stage,
    )
}

pub(super) fn difficulty_layout(memory: &Memory<'_>, seat: usize) -> Option<Layout> {
    let (ui, screen, _) = active_screen(memory)?;
    let directory = *lobby::difficulty_panels(memory, screen)?.get(seat)?;
    let panel = memory.read::<0x204>(directory)?;
    if word(&panel, 0)? != PANEL_DIRECTORY || panel[0x170] != 0 {
        return None;
    }
    let selected = word(&panel, 0x1f4)?;
    let camera = Camera::read(memory, word(&panel, 0x200)?)?;
    let kind = ScreenKind::Difficulty;
    let (rows, _) = buttons::read(memory, directory, &panel, &camera, kind)?;
    if !rows.iter().any(|row| row.id == selected) {
        return None;
    }
    let prompts = help_bar::read(
        memory,
        word(&ui, 0x78)?,
        screen,
        kind,
        word(&ui, 0x34)?,
        crate::state().menu.settings_viewport,
    )
    .unwrap_or_default();
    Some(Layout {
        kind,
        screen,
        directory,
        rows,
        selected,
        prompts,
        ..Layout::default()
    })
}

fn layout(
    memory: &Memory<'_>,
    count: &dyn Fn(u32) -> Option<u32>,
    ui: [u8; 124],
    screen: u32,
    current: [u8; 52],
) -> Option<Layout> {
    // The gameplay panel has no menu directory. Only the active screen
    // owns gameplay controls. Pause, song selection and dialogs stay menus.
    let kind = screen_kind(memory, &current);
    if kind == ScreenKind::Gameplay {
        return Some(Layout {
            screen,
            kind,
            ..Layout::default()
        });
    }
    let panel = memory.read::<48>(word(&current, 0x30)?)?;
    if word(&panel, 0x24)? != 1 {
        return None;
    }
    let directory = word(&panel, 4)?;
    let active = memory.read::<0x204>(directory)?;
    if word(&active, 0)? != PANEL_DIRECTORY {
        return None;
    }
    let focus = word(&active, 0x1f4)?;
    let default_camera = word(&ui, 0x34)?;
    let prompts = help_bar::read(
        memory,
        word(&ui, 0x78)?,
        screen,
        kind,
        default_camera,
        crate::state().menu.settings_viewport,
    )
    .unwrap_or_default();
    if focus == 0 {
        return help_bar::back_only(screen, directory, prompts);
    }
    let local_camera = word(&active, 0x200)?;
    let camera = Camera::read(
        memory,
        if local_camera != 0 {
            local_camera
        } else {
            default_camera
        },
    )?;
    let mut song_bar = None;
    let (rows, selected, list, sliders) = if memory.read::<4>(focus)?
        == list_slots::BAND_LIST.to_be_bytes()
    {
        let Some((rows, selected, window)) =
            list_slots::read(memory, &camera, directory, focus, count)
        else {
            return help_bar::back_only(screen, directory, prompts);
        };
        if memory.read::<19>(word(&current, 0x18)?) == Some(*b"song_select_screen\0") {
            #[cfg(feature = "song-benchmark")]
            if window.first == window.destination && !rows.is_empty() {
                list_slots::report_song_rows(memory, focus, selected, &window);
            }
            song_bar = song_scroll::read(
                memory,
                &camera.with_viewport(crate::state().menu.settings_viewport),
                directory,
                &active,
                window,
            );
        }
        (rows, selected, Some(window), Vec::new())
    } else {
        let (rows, sliders) = buttons::read(memory, directory, &active, &camera, kind)?;
        if !rows.iter().any(|row| row.id == focus) && !sliders.iter().any(|s| s.component == focus)
        {
            return None;
        }
        (rows, focus, None, sliders)
    };
    Some(Layout {
        kind,
        list,
        song_bar,
        sliders,
        player: local_player(memory),
        screen,
        directory,
        rows,
        selected,
        prompts,
    })
}

#[cfg(test)]
mod tests;
