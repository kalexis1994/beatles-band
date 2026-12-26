//! Bind by panel ownership and label name. Projection only sizes and places
//! the vector replacement after the session has resolved the seat's device.
use super::{Camera, Component, Directory, Memory, Property, word};
use crate::local_lobby::selector::StylePrompt;
use input_prompts::controls::Device;

const OPACITY: u32 = 0x1d0;

pub(super) struct Label {
    component: Component,
    saved: Option<[u8; 4]>,
}

impl Label {
    pub fn bind(memory: &Memory<'_>, panel: u32) -> Option<Self> {
        let component = Directory::read(memory, panel)?.component(
            memory,
            "style_icon.lbl",
            super::super::LABEL,
        )?;
        Some(Self {
            component,
            saved: None,
        })
    }

    fn opacity(&self) -> Option<u32> {
        self.component.base.checked_add(OPACITY)
    }

    pub fn restore(&mut self, memory: &Memory<'_>, write: &impl Fn(Property) -> bool) {
        if let Some(saved) = self.saved
            && let Some(address) = self.opacity()
            && self.component.validate(memory).is_some()
            && let Some(current) = memory.read::<4>(address)
            && (current != [0; 4] || write(Property::new(address, &saved)))
        {
            self.saved = None;
        }
    }

    pub fn update(
        &mut self,
        memory: &Memory<'_>,
        device: Option<Device>,
        write: &impl Fn(Property) -> bool,
    ) -> Option<StylePrompt> {
        if device.is_none() && self.saved.is_none() {
            return None;
        }
        self.component.validate(memory)?;
        let address = self.opacity()?;
        let current = memory.read::<4>(address)?;
        if current != [0; 4] {
            self.saved = None;
        }
        let original = self.saved.unwrap_or(current);
        let Some(prompt) =
            device.and_then(|source| self.project(memory, source, f32::from_be_bytes(original)))
        else {
            self.restore(memory, write);
            return None;
        };
        if self.saved.is_none() {
            if current == [0; 4] || !write(Property::new(address, &[0; 4])) {
                return None;
            }
            self.saved = Some(current);
        }
        Some(prompt)
    }

    fn project(&self, memory: &Memory<'_>, device: Device, opacity: f32) -> Option<StylePrompt> {
        let component = self.component;
        let label = memory.read::<0x14c>(component.base)?;
        if label[4] != 1 {
            return None;
        }
        let directory = memory.read::<0x204>(component.owner)?;
        let camera = Camera::read(memory, word(&directory, 0x200)?)?;
        let target = camera.target(memory, component.base, &label)?;
        // style_icon.lbl is right-aligned against the handedness caption.
        // Center the symbol inside its own line, including during camera motion.
        let [right, y] = camera.track(&label, [0., 0.])?[0];
        let center = [right - target.bounds.width() * 0.5, y];
        StylePrompt::projected(device, center, target.bounds.height(), opacity)
    }
}
