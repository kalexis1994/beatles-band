//! Play named menu sequences through BLES00532's own Synth and SFX mixer.
//! No bank pointers are retained across scene changes.
use super::dispatch::Guest;

pub(super) const THE_SYNTH: u32 = 0x00c1_a1b8;
const SYNTH_PS3: u32 = 0x00b0_8198;
const PLAY_SEQUENCE: u32 = 0x0051_0000;
const NEW: u32 = 0x005b_efe8;
const DELETE: u32 = 0x005b_e998;

#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Cue {
    Focus,
    Select,
    Back,
}

impl Cue {
    fn name(self) -> &'static str {
        match self {
            Self::Focus => "button_toggle_guitar",
            Self::Select => "button_select_guitar",
            Self::Back => "button_back_guitar",
        }
    }

    // Called on the polling PPU thread after releasing the input lock.
    pub(super) fn play(self, guest: &impl Guest) {
        if self.dispatch(guest).is_none() {
            static WARN: std::sync::Once = std::sync::Once::new();
            WARN.call_once(|| eprintln!("[ui] Menu sound bank unavailable"));
        }
    }

    fn dispatch(self, guest: &impl Guest) -> Option<()> {
        let synth = guest.word(THE_SYNTH)?;
        if guest.word(synth)? != SYNTH_PS3 {
            return None;
        }
        let mut name = [0u8; 128];
        let bytes = self.name().as_bytes();
        name.get_mut(..bytes.len())?.copy_from_slice(bytes);
        let buffer = guest.call(NEW, [name.len() as u64, 0, 0, 0])?;
        if !(0x1000_0000..=0x1fff_ff80).contains(&buffer) || !buffer.is_multiple_of(4) {
            return None;
        }
        // Synth searches its loaded banks synchronously by name and owns
        // the selected sequence. Only the temporary query belongs to us.
        let played = guest.initialize(buffer, &name)
            && guest
                .call(PLAY_SEQUENCE, [synth.into(), buffer.into(), 0, 0])
                .is_some();
        guest.call(DELETE, [buffer.into(), 0, 0, 0])?;
        played.then_some(())
    }
}
