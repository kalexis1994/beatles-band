//! Independently constructed BandButtons. The guest copy constructor shares
//! style resources through engine references. No directory slot is borrowed.
use super::{Memory, word};
use crate::menu::dispatch::Guest;

const NEW: u32 = 0x005b_efe8;
const DELETE: u32 = 0x005b_e998;
const CONSTRUCT: u32 = 0x001d_ab90;
const COPY: u32 = 0x001d_a770;
const DESTROY_AND_DELETE: u32 = 0x001d_c510;
const SET_DISPLAY_TEXT: u32 = 0x0039_7470;
const SET_STATE: u32 = 0x001d_adb8;
const INVALIDATE_TRANSFORM: u32 = 0x0049_a228;
const DRAW_LABEL: u32 = 0x0039_7e58;
const CAPACITY: usize = 128;

fn allocate(guest: &impl Guest, size: u32) -> Option<u32> {
    let base = guest.call(NEW, [size.into(), 0, 0, 0])?;
    ((0x1000_0000..=0x2000_0000 - size).contains(&base) && base.is_multiple_of(16)).then_some(base)
}

pub(super) struct NativeButton {
    pub base: u32,
    text: String,
}

impl NativeButton {
    pub fn create(guest: &impl Guest, source: u32) -> Option<Self> {
        let object = source.checked_add(0x1f8)?;
        // BandButton includes the virtual Hmx::Object base at +0x1f8.
        let base = allocate(guest, 0x230)?;
        if guest.call(CONSTRUCT, [base.into(), 0, 0, 0]).is_none() {
            guest.call(DELETE, [base.into(), 0, 0, 0]);
            return None;
        }
        let button = Self {
            base,
            text: String::new(),
        };
        if guest
            .call(COPY, [base.into(), object.into(), 0, 0])
            .is_none()
        {
            button.release(guest);
            return None;
        }
        Some(button)
    }

    pub fn read(&self, memory: &Memory<'_>, parent: u32) -> Option<[u8; 0x218]> {
        let bytes = memory.read::<0x218>(self.base)?;
        (word(&bytes, 0)? == 0xac7300
            && word(&bytes, 0x1f8)? == 0xac745c
            && word(&bytes, 0x204)? == self.base + 0x1f8
            && word(&bytes, 0x214)? == 0
            && word(&bytes, 0x4c)? == parent)
            .then_some(bytes)
    }

    pub fn prepare(
        &mut self,
        guest: &impl Guest,
        text: &str,
        x: f32,
        z: f32,
        focused: bool,
    ) -> Option<()> {
        if self.text != text {
            set_caption(guest, self.base, text)?;
            self.text = text.to_owned();
        }
        let height = self.base + 0x98;
        let horizontal = self.base + 0x90;
        if guest.word(height)? != z.to_bits() || guest.word(horizontal)? != x.to_bits() {
            if !guest.initialize(height, &z.to_be_bytes())
                || !guest.initialize(horizontal, &x.to_be_bytes())
            {
                return None;
            }
            guest.call(INVALIDATE_TRANSFORM, [(self.base + 0x40).into(), 0, 0, 0])?;
        }
        if guest.word(self.base + 0x100)? != u32::from(focused) {
            guest.call(SET_STATE, [self.base.into(), focused.into(), 0, 0])?;
        }
        Some(())
    }

    /// Preserve the user's capitalization and fit the text to its column.
    /// Configure only independently constructed buttons before typesetting.
    pub fn mixed_case(&mut self, guest: &impl Guest, width: f32) -> Option<()> {
        if !width.is_finite() || width <= 0. {
            return None;
        }
        for (offset, value) in [(0x194, 0), (0x1ac, width.to_bits())] {
            let address = self.base + offset;
            if guest.word(address)? != value {
                if !guest.initialize(address, &value.to_be_bytes()) {
                    return None;
                }
                self.text.clear();
            }
        }
        Some(())
    }

    pub fn set_opacity(&self, guest: &impl Guest, alpha: u8) -> Option<()> {
        let address = self.base + 0x1d0;
        let opacity = f32::from(alpha) / 255.;
        if guest.word(address)? != opacity.to_bits()
            && !guest.initialize(address, &opacity.to_be_bytes())
        {
            return None;
        }
        Some(())
    }

    pub fn draw(&self, guest: &impl Guest) -> bool {
        guest
            .call(DRAW_LABEL, [self.base.into(), 0, 0, 0])
            .is_some()
    }

    pub fn release(self, guest: &impl Guest) {
        // The deleting destructor also releases the text object, parent
        // and any navigation references retained by BandButton::Copy.
        guest.call(DESTROY_AND_DELETE, [self.base.into(), 0, 0, 0]);
    }
}

pub(super) fn set_caption(guest: &impl Guest, base: u32, text: &str) -> Option<()> {
    write_caption(guest, base, text, true)
}

/// Keep the localization token when it also identifies a native menu action.
/// BLES00532 SetDisplayText clears the symbol at +0x160 when r5 is nonzero.
pub(super) fn relabel_action(guest: &impl Guest, base: u32, text: &str) -> Option<()> {
    write_caption(guest, base, text, false)
}

fn write_caption(guest: &impl Guest, base: u32, text: &str, clear_token: bool) -> Option<()> {
    let buffer = caption(text)?;
    let address = allocate(guest, CAPACITY as u32)?;
    let copied = guest.initialize(address, &buffer)
        && guest
            .call(
                SET_DISPLAY_TEXT,
                [base.into(), address.into(), clear_token.into(), 0],
            )
            .is_some();
    guest.call(DELETE, [address.into(), 0, 0, 0])?;
    if !copied {
        return None;
    }
    Some(())
}

fn caption(text: &str) -> Option<[u8; CAPACITY]> {
    if text.is_empty() || text.len() >= CAPACITY || text.chars().any(char::is_control) {
        return None;
    }
    let mut bytes = [0; CAPACITY];
    bytes[..text.len()].copy_from_slice(text.as_bytes());
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    struct Calls(RefCell<Vec<u32>>, u32);
    impl Guest for Calls {
        fn call(&self, entry: u32, _: [u64; 4]) -> Option<u32> {
            self.0.borrow_mut().push(entry);
            (entry != COPY).then_some(self.1)
        }
        fn word(&self, _: u32) -> Option<u32> {
            None
        }
        fn initialize(&self, _: u32, _: &[u8]) -> bool {
            false
        }
    }
    #[test]
    fn relabeling_an_action_keeps_its_native_token() {
        struct ActionLabel;
        impl Guest for ActionLabel {
            fn call(&self, entry: u32, arguments: [u64; 4]) -> Option<u32> {
                match entry {
                    NEW => Some(0x10000000),
                    SET_DISPLAY_TEXT => {
                        assert_eq!(arguments, [0x4100, 0x10000000, 0, 0]);
                        Some(0)
                    }
                    DELETE => Some(0),
                    _ => None,
                }
            }
            fn word(&self, _: u32) -> Option<u32> {
                None
            }
            fn initialize(&self, address: u32, bytes: &[u8]) -> bool {
                address == 0x10000000 && bytes.starts_with(b"SONG MANAGER\0")
            }
        }
        assert_eq!(
            relabel_action(&ActionLabel, 0x4100, "SONG MANAGER"),
            Some(())
        );
    }

    #[test]
    fn rejects_invalid_allocations_and_releases_constructed_buttons_on_failure() {
        for address in [0, 0x10000008, 0x1ffffff0, u32::MAX] {
            let guest = Calls(RefCell::default(), address);
            assert!(NativeButton::create(&guest, 0x11000000).is_none());
            assert_eq!(*guest.0.borrow(), [NEW]);
        }
        let guest = Calls(RefCell::default(), 0x10000000);
        assert!(NativeButton::create(&guest, 0x11000000).is_none());
        assert_eq!(
            *guest.0.borrow(),
            [NEW, CONSTRUCT, COPY, DESTROY_AND_DELETE]
        );
        assert!(caption(&"á".repeat(64)).is_none());
        assert!(caption("x\0y").is_none());
        assert_eq!(&caption("á").unwrap()[..3], b"\xc3\xa1\0");
    }
}
