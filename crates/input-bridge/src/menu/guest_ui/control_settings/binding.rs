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

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Binding {
    pub screen: u32,
    pub directory: u32,
    pub buttons: [u32; 5],
    pub parent: u32,
}

fn matches_name(memory: &Memory<'_>, key: u32, expected: &str) -> bool {
    memory.read::<24>(key).is_some_and(|bytes| {
        bytes.starts_with(expected.as_bytes()) && bytes.get(expected.len()) == Some(&0)
    })
}

impl Binding {
    pub(super) fn read(memory: &Memory<'_>, layout: &Layout) -> Option<Self> {
        if layout.rows.len() != OPTIONS.len() || layout.list.is_some() || !layout.sliders.is_empty()
        {
            return None;
        }
        let screen = memory.read::<52>(layout.screen)?;
        if word(&screen, 0)? != 0xac3440
            || !matches_name(memory, word(&screen, 0x18)?, "main_screen_2_popup")
        {
            return None;
        }
        let mut buttons = [0; 5];
        let mut parent = 0;
        for row in &layout.rows {
            let button = memory.read::<0x218>(row.id)?;
            let name_address = word(&button, 0x210)?;
            let token_address = word(&button, 0x160)?;
            let index = OPTIONS.iter().position(|(name, token)| {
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
        let last = z(4)?;
        let step = last - z(3)?;
        let height = last + step * (row as f32 - 4.);
        (step.abs() > f32::EPSILON && height.is_finite()).then_some(height)
    }
}

#[cfg(test)]
mod tests;
