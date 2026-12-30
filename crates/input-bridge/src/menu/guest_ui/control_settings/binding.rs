//! The popup is shared by Options and Extras. Match the active menu by
//! its authored tokens before deriving spacing from any transform.
use super::super::{Layout, Memory, projection::scalar, word};
mod placement;
pub(super) use placement::Placement;

const OPTIONS: [(&str, &str); 5] = [
    ("button_01.btn", "gameplay"),
    ("button_02.btn", "global_options"),
    ("button_03.btn", "av_settings"),
    ("button_04.btn", "options_managedata"),
    ("button_05.btn", "calibration"),
];

pub(super) const NATIVE_ROWS: usize = OPTIONS.len();

pub(super) const GAME_OPTIONS: [(&str, &str); 4] = [
    ("hyperspeed.btn", "mod_doublespeed"),
    ("realistic.btn", "realistic_mode"),
    ("performance.btn", "mod_nohud"),
    ("default_lb.btn", "default_leaderboard"),
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Binding {
    pub screen: u32,
    pub directory: u32,
    buttons: [u32; OPTIONS.len()],
    pub game_options: bool,
    pub parent: u32,
}

fn matches_name(memory: &Memory<'_>, key: u32, expected: &str) -> bool {
    memory.read::<24>(key).is_some_and(|bytes| {
        bytes.starts_with(expected.as_bytes()) && bytes.get(expected.len()) == Some(&0)
    })
}

impl Binding {
    fn last_index(self) -> usize {
        if self.game_options {
            GAME_OPTIONS.len() - 1
        } else {
            OPTIONS.len() - 1
        }
    }

    pub(super) fn last(self) -> u32 {
        self.buttons[self.last_index()]
    }
    pub(super) fn active_buttons(&self) -> &[u32] {
        &self.buttons[..=self.last_index()]
    }
    pub(super) fn contains(self, button: u32) -> bool {
        self.active_buttons().contains(&button)
    }

    pub(super) fn read(memory: &Memory<'_>, layout: &Layout) -> Option<Self> {
        if layout.list.is_some() || !layout.sliders.is_empty() {
            return None;
        }
        let screen = memory.read::<52>(layout.screen)?;
        let name = word(&screen, 0x18)?;
        let game_options = match word(&screen, 0)? {
            0xac3440 if matches_name(memory, name, "main_screen_2_popup") => false,
            0xac3998 if matches_name(memory, name, "global_options_screen") => true,
            _ => return None,
        };
        let expected = if game_options {
            &GAME_OPTIONS[..]
        } else {
            &OPTIONS[..]
        };
        if layout.rows.len() != expected.len() {
            return None;
        }
        let mut buttons = [0; 5];
        let mut parent = 0;
        for row in &layout.rows {
            let button = memory.read::<0x218>(row.id)?;
            let name_address = word(&button, 0x210)?;
            let token_address = word(&button, 0x160)?;
            let index = expected.iter().position(|(name, token)| {
                matches_name(memory, name_address, name)
                    && matches_name(memory, token_address, token)
            })?;
            let group = word(&button, 0x4c)?;
            if word(&button, 0)? != 0xac7300
                || word(&button, 0x1f8)? != 0xac745c
                || word(&button, 0x204)? != row.id.checked_add(0x1f8)?
                || word(&button, 0x214)? != layout.directory
                || word(&button, 0x40)? != 0xac73a4
                || group == 0
                || (parent != 0 && group != parent)
                || buttons[index] != 0
                || button[4] != 1
            {
                return None;
            }
            parent = group;
            buttons[index] = row.id;
        }
        Some(Self {
            screen: layout.screen,
            directory: layout.directory,
            buttons,
            game_options,
            parent,
        })
    }

    pub(super) fn height(&self, memory: &Memory<'_>, row: usize) -> Option<f32> {
        let z = |index: usize| {
            scalar(
                &memory.read::<4>(self.buttons[index].checked_add(0x98)?)?,
                0,
            )
        };
        let index = self.last_index();
        let last = z(index)?;
        let step = last - z(index - 1)?;
        let height = last + step * (row as f32 - index as f32);
        (step.abs() > f32::EPSILON && height.is_finite()).then_some(height)
    }
}

#[cfg(test)]
mod tests;
