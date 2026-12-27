//! The pale back layer of the clouds sits directly behind the two outer
//! columns. Keep the front layer intact and restore the palette on exit.
use super::super::{MATERIAL, background};
use super::{Component, Memory, Property, word};

const COLOR: u32 = 0x30;
const NAMES: [&[u8]; 2] = [b"cloudBack.mat\0", b"cloudBack01.mat\0"];

pub(super) struct CloudLighting {
    layers: [(Component, [u8; 12]); 2],
}

impl CloudLighting {
    pub(super) fn bind(memory: &Memory<'_>, panel: u32) -> Option<Self> {
        let owner = background::directory(memory, panel)?;
        let entries = background::entries(memory, owner)?;
        let mut layers = [None; 2];
        for entry in entries.as_chunks::<8>().0 {
            let Some(name) = memory.read::<20>(word(entry, 0)?) else {
                continue;
            };
            let Some(index) = NAMES.iter().position(|key| name.starts_with(key)) else {
                continue;
            };
            let base = word(entry, 4)?;
            let material = Component {
                base,
                owner,
                kind: MATERIAL,
            };
            material.validate(memory)?;
            let color = memory.read(base.checked_add(COLOR)?)?;
            if layers[index].replace((material, color)).is_some() {
                return None;
            }
        }
        Some(Self {
            layers: [layers[0]?, layers[1]?],
        })
    }

    pub(super) fn apply(
        &self,
        memory: &Memory<'_>,
        write: &impl Fn(Property) -> bool,
        active: bool,
    ) {
        for (material, original) in self.layers {
            if material.validate(memory).is_none() {
                continue;
            }
            let shade = [0.08f32, 0.24, 0.3].map(f32::to_be_bytes);
            let Some(address) = material.base.checked_add(COLOR) else {
                continue;
            };
            let (expected, value) = if active {
                (original.as_slice(), shade.as_flattened())
            } else {
                (shade.as_flattened(), original.as_slice())
            };
            if memory.read::<12>(address).as_ref().map(|c| c.as_slice()) == Some(expected)
                && !write(Property::new(address, value))
            {
                eprintln!("[difficulty] Could not update the cloud material");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[test]
    fn restores_only_tints_still_owned_by_the_difficulty_scene() {
        let bytes = RefCell::new([0u8; 512]);
        let original = [0x3f; 12];
        let layers = [128u32, 256].map(|base| {
            let material = Component {
                base,
                kind: MATERIAL,
                owner: 64,
            };
            for (offset, value) in [(0, MATERIAL), (12, base), (28, 64)] {
                bytes.borrow_mut()[(base + offset) as usize..][..4]
                    .copy_from_slice(&value.to_be_bytes());
            }
            bytes.borrow_mut()[(base + COLOR) as usize..][..12].copy_from_slice(&original);
            (material, original)
        });
        let lighting = CloudLighting { layers };
        let memory = Memory(&|address, out| {
            out.copy_from_slice(&bytes.borrow()[address as usize..][..out.len()]);
            true
        });
        let write = |edit: Property| {
            let (address, value) = edit.bytes();
            bytes.borrow_mut()[address as usize..][..12].copy_from_slice(value);
            true
        };
        lighting.apply(&memory, &write, true);
        assert_ne!(memory.read::<12>(128 + COLOR), Some(original));
        bytes.borrow_mut()[(256 + COLOR) as usize..][..12].fill(1);
        lighting.apply(&memory, &write, false);
        assert_eq!(memory.read::<12>(128 + COLOR), Some(original));
        assert_eq!(memory.read::<12>(256 + COLOR), Some([1; 12]));
    }
}
