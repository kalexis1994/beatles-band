//! The SDK reports PS3 digital button bits for every gamepad family.
//! Translate a complete packet at once so chords never cascade through swaps.
use crate::{controller_profiles::Family, instrument_bindings::InstrumentKeys};
use input_prompts::controls::Button;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Layout {
    pub icons: Option<Family>,
    guitar_and_bass: [u16; 8],
    drums: [u16; 5],
}

impl Default for Layout {
    fn default() -> Self {
        let button = |group: InstrumentKeys, i| group.button(i).map_or(0, |b| b as u16);
        Self {
            icons: None,
            guitar_and_bass: std::array::from_fn(|i| button(InstrumentKeys::Strings, i)),
            drums: std::array::from_fn(|i| button(InstrumentKeys::Drums, i)),
        }
    }
}

fn assignable(bit: u16) -> bool {
    bit.is_power_of_two() && bit != Button::Start as u16
}

impl Layout {
    pub fn buttons(&self, group: InstrumentKeys) -> &[u16] {
        match group {
            InstrumentKeys::Strings => &self.guitar_and_bass,
            InstrumentKeys::Drums => &self.drums,
        }
    }

    pub fn valid(&self) -> bool {
        [self.guitar_and_bass.as_slice(), self.drums.as_slice()]
            .into_iter()
            .all(|bits| {
                bits.iter()
                    .enumerate()
                    .all(|(i, &bit)| assignable(bit) && !bits[..i].contains(&bit))
            })
    }

    pub fn assign(&mut self, group: InstrumentKeys, index: usize, bit: u16) -> bool {
        let bindings: &mut [u16] = match group {
            InstrumentKeys::Strings => &mut self.guitar_and_bass,
            InstrumentKeys::Drums => &mut self.drums,
        };
        if !assignable(bit) || index >= bindings.len() {
            return false;
        }
        if let Some(other) = bindings.iter().position(|&button| button == bit) {
            bindings.swap(index, other);
        } else {
            bindings[index] = bit;
        }
        true
    }

    pub fn translate(&self, group: InstrumentKeys, physical: u16) -> u16 {
        let mut passthrough = physical;
        let mut actions = 0;
        for (i, &source) in self.buttons(group).iter().enumerate() {
            let Some(action) = group.button(i) else {
                continue;
            };
            passthrough &= !(source | action as u16);
            if physical & source != 0 {
                actions |= action as u16;
            }
        }
        passthrough | actions
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_swap_preserves_chords_and_unused_buttons_without_leaking_the_original_action() {
        let mut layout = Layout::default();
        let guitar = InstrumentKeys::Strings;
        let green = Button::Cross as u16;
        let red = Button::Circle as u16;
        let trigger = Button::RightTrigger as u16;
        assert!(layout.valid());
        assert_eq!(layout.translate(guitar, u16::MAX), u16::MAX);
        assert!(layout.assign(guitar, 0, red));
        assert_eq!(layout.translate(guitar, red), green);
        assert_eq!(layout.translate(guitar, green | red), green | red);
        assert!(layout.assign(guitar, 1, trigger));
        assert_eq!(layout.translate(guitar, green), 0);
        assert_eq!(layout.translate(guitar, trigger | red), green | red);
        assert_eq!(
            layout.translate(InstrumentKeys::Drums, green | red),
            green | red
        );
        for bit in [0, green | red, Button::Start as u16] {
            assert!(!layout.assign(guitar, 0, bit));
        }
        assert!(!layout.assign(guitar, 8, red));
        layout.drums[0] = layout.drums[1];
        assert!(!layout.valid());
    }
}
