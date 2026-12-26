//! Inventory only. Query endpoint names without opening the ports or
//! interfering with a DAW which may already own an input.
use std::time::{Duration, Instant};

#[derive(Default)]
pub(crate) struct Inventory {
    pub names: Vec<String>,
    sampled: Option<Instant>,
}

impl Inventory {
    pub fn refresh(&mut self) {
        let now = Instant::now();
        if self
            .sampled
            .is_some_and(|last| now.duration_since(last) < Duration::from_secs(1))
        {
            return;
        }
        self.sampled = Some(now);
        #[cfg(windows)]
        {
            self.names = enumerate();
        }
    }
}

fn display_name(index: usize, raw: &[u16]) -> String {
    let end = raw.iter().position(|&c| c == 0).unwrap_or(raw.len());
    let name: String = String::from_utf16_lossy(&raw[..end])
        .chars()
        .filter(|c| !c.is_control() && !matches!(c, '<' | '>'))
        .flat_map(char::to_uppercase)
        .take(29)
        .collect();
    format!("MIDI {}   -   {}", index + 1, name.trim())
}

#[cfg(windows)]
#[allow(unsafe_code)]
fn enumerate() -> Vec<String> {
    use windows_sys::Win32::Media::Audio::{MIDIINCAPSW, midiInGetDevCapsW, midiInGetNumDevs};
    // SAFETY: the count query takes no arguments. Each call gets a live
    // exclusive structure of the declared size. Hot removal returns an error.
    let count = unsafe { midiInGetNumDevs() };
    (0..count as usize)
        .filter_map(|index| {
            let mut caps = MIDIINCAPSW::default();
            // SAFETY: WinMM writes synchronously and retains no caller memory.
            let status =
                unsafe { midiInGetDevCapsW(index, &mut caps, size_of::<MIDIINCAPSW>() as u32) };
            if status != 0 {
                return None;
            }
            let name = caps.szPname;
            Some(display_name(index, &name))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn names_are_bounded_and_do_not_include_driver_padding() {
        assert_eq!(
            super::display_name(1, &"Pad\nOne\0more".encode_utf16().collect::<Vec<_>>()),
            "MIDI 2   -   PADONE"
        );
        assert!(super::display_name(3, &[0xd800; 32]).len() < 128);
    }
}
