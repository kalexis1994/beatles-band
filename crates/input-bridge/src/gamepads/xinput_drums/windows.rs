//! Keep the Windows ABI out of drum interpretation and player routing.
use super::Slot;
use windows_sys::Win32::UI::Input::XboxController::{
    XINPUT_CAPABILITIES, XINPUT_STATE, XInputGetCapabilities, XInputGetState,
};

impl Slot {
    pub(super) fn capabilities(self) -> Option<XINPUT_CAPABILITIES> {
        let mut caps = XINPUT_CAPABILITIES::default();
        // SAFETY: a checked user index and writable, initialized storage.
        // Zero requests all device subtypes, including instruments.
        (unsafe { XInputGetCapabilities(self.0, 0, &mut caps) } == 0).then_some(caps)
    }

    pub(super) fn state(self) -> Option<XINPUT_STATE> {
        let mut state = XINPUT_STATE::default();
        // SAFETY: XInput writes one state for this slot during the call.
        // Nothing retains the borrow, and failed reads never publish a hit.
        (unsafe { XInputGetState(self.0, &mut state) } == 0).then_some(state)
    }
}
