//! Update only the current help bar's validated action captions. Preserve
//! the original text until the guest replaces it or the editor closes.
use super::super::native_button::set_caption;
use super::{Guest, Item, Layout, Memory, Navigation, word};
use crate::ui_locale::Labels;
use input_prompts::controls::Button;

#[derive(Default)]
struct Caption {
    owner: u32,
    original: String,
    applied: String,
}

impl Caption {
    fn update(
        &mut self,
        memory: &Memory<'_>,
        guest: &impl Guest,
        id: u32,
        replacement: Option<&str>,
    ) -> Option<()> {
        if self.owner == 0 && replacement.is_none() {
            return Some(());
        }
        let label = memory.read::<0x160>(id)?;
        if word(&label, 0)? != 0xab_ae48 || label[4] != 1 {
            return None;
        }
        let bytes = memory.read::<128>(word(&label, 0x15c)?)?;
        let end = bytes.iter().position(|&b| b == 0)?;
        let current = std::str::from_utf8(&bytes[..end]).ok()?;
        if self.owner != id || current != self.applied {
            *self = Self::default();
            replacement?;
            self.owner = id;
            self.original = current.to_owned();
        }
        let next = replacement.unwrap_or(&self.original);
        if next != current {
            set_caption(guest, id, next)?;
        }
        self.applied = next.to_owned();
        if replacement.is_none() {
            *self = Self::default();
        }
        Some(())
    }
}

#[derive(Default)]
pub(super) struct Footer {
    confirm: Caption,
    cancel: Caption,
}

impl Footer {
    pub fn update(
        &mut self,
        memory: &Memory<'_>,
        guest: &impl Guest,
        layout: &Layout,
        nav: &Navigation,
        labels: &Labels,
    ) {
        use super::navigation::AudioControl;
        let editing = nav.editing_output.is_some() || nav.audio.editing.is_some();
        let confirm = match nav.selected {
            Some(Item::Output(_) | Item::Device(_)) if editing => {
                Some(labels.pc_confirm_setting.as_ref())
            }
            Some(Item::Device(
                AudioControl::Output | AudioControl::Microphone | AudioControl::Volume,
            )) => Some(labels.pc_change_setting.as_ref()),
            Some(Item::Device(AudioControl::Monitor)) => Some(labels.pc_change_option.as_ref()),
            Some(Item::Output(control)) if control.selector().is_some() => {
                Some(labels.pc_change_setting.as_ref())
            }
            Some(Item::Output(control)) if control.check(nav.output).is_some() => {
                Some(labels.pc_change_option.as_ref())
            }
            _ => None,
        };
        for target in &layout.prompts {
            match target.action {
                Some(Button::Cross) => self.confirm.update(memory, guest, target.id, confirm),
                Some(Button::Circle) => self.cancel.update(
                    memory,
                    guest,
                    target.id,
                    editing.then_some(labels.pc_cancel_capture.as_ref()),
                ),
                _ => continue,
            };
        }
    }
}
