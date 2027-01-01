//! SDL is initialized without video or audio. The game owns its window,
//! event loop and audio devices. All calls are serialized by GAMEPADS.
pub(super) mod joystick;
#[cfg(any(test, feature = "song-benchmark"))]
mod virtual_guitar;
#[cfg(any(test, feature = "song-benchmark"))]
pub(super) use virtual_guitar::VirtualGuitar;
#[cfg(test)]
mod virtual_joystick_tests;
use super::{
    Family, bridge::Report, emulation, generic_guitar::Profiles, instrument_hid,
    instrument_reader::Reader, xinput_drums,
};
use crate::guitar::Model;
use input_prompts::guitar::Style;
use sdl3_sys::everything::*;
use std::{ffi::CStr, ptr::NonNull};

pub(super) fn start() -> bool {
    // SAFETY: called from main before running the game. The error string
    // belongs to this thread and is consumed before the next SDL call.
    unsafe {
        if !SDL_InitSubSystem(SDL_INIT_GAMEPAD) {
            let error = CStr::from_ptr(SDL_GetError()).to_string_lossy();
            eprintln!("[gamepads] SDL initialization failed, using XInput: {error}");
            return false;
        }
        SDL_SetGamepadEventsEnabled(false);
        SDL_SetJoystickEventsEnabled(false);
    }
    true
}

pub(super) fn stop() {
    // SAFETY: all controllers have been dropped on shutdown.
    unsafe { SDL_QuitSubSystem(SDL_INIT_GAMEPAD) }
}

pub(super) fn update() {
    // SAFETY: the subsystem remains initialized while the registry exists.
    unsafe { SDL_UpdateGamepads() }
}

pub(super) fn has_mapping(id: u32, profiles: &Profiles) -> bool {
    joystick::mapping(SDL_JoystickID(id), profiles).is_some()
        || instrument_hid::receiver(SDL_JoystickID(id)).is_some()
}

fn drum_slot(id: SDL_JoystickID) -> Option<xinput_drums::Slot> {
    // SAFETY: SDL checks removed IDs. Parse the borrowed path immediately,
    // before another SDL call could invalidate its storage.
    unsafe {
        if SDL_GetJoystickTypeForID(id) != SDL_JOYSTICK_TYPE_DRUM_KIT {
            return None;
        }
        let path = SDL_GetJoystickPathForID(id);
        if path.is_null() {
            return None;
        }
        xinput_drums::Slot::from_path(CStr::from_ptr(path).to_bytes())
    }
}

pub(super) fn connected_ids(profiles: &Profiles) -> Option<Vec<u32>> {
    joystick_ids(|id| {
        // SAFETY: SDL checks the ID even if it disappeared during the scan.
        (unsafe { SDL_IsGamepad(id) })
            || drum_slot(id).is_some()
            || instrument_hid::receiver(id).is_some()
            || joystick::mapping(id, profiles).is_some()
    })
}

pub(super) fn joystick_ids(include: impl Fn(SDL_JoystickID) -> bool) -> Option<Vec<u32>> {
    let mut count = 0;
    // SAFETY: SDL returns an owned array of count instance IDs. Copy the
    // values before freeing its allocation, including an empty result.
    unsafe {
        let ids = NonNull::new(SDL_GetJoysticks(&mut count))?;
        let result = usize::try_from(count).ok().map(|len| {
            std::slice::from_raw_parts(ids.as_ptr(), len)
                .iter()
                .filter(|&&id| include(id))
                .map(|id| id.0)
                .collect()
        });
        SDL_free(ids.as_ptr().cast());
        result
    }
}

pub(super) struct Controller {
    pub id: u32,
    pub family: Family,
    pub identity: std::sync::Arc<str>,
    handle: Handle,
}

enum Handle {
    Gamepad(NonNull<SDL_Gamepad>),
    Guitar(Style, Reader<crate::guitar::Player>),
    Drums(Reader<crate::usb_drums::Player>),
    Mapped(Box<joystick::Guitar>),
    Emulated(Box<emulation::Receiver>),
}

impl Model {
    pub(super) fn style(self) -> Style {
        match self {
            Self::RockBand => Style::RockBand,
            Self::GuitarHero | Self::GuitarHero5 | Self::WorldTour => Style::GuitarHero,
            Self::Live => Style::Live,
            Self::Mustang => Style::Mustang,
            Self::Squier => Style::Squier,
        }
    }
}

// SAFETY: SDL permits reading, rumbling and closing gamepads from any thread.
// The pointer owns one open reference, never escapes, and is closed exactly once.
unsafe impl Send for Controller {}

impl Drop for Controller {
    fn drop(&mut self) {
        // SAFETY: the subsystem outlives the registry and this open reference.
        if let Handle::Gamepad(pad) = self.handle {
            unsafe { SDL_CloseGamepad(pad.as_ptr()) }
        }
    }
}

impl Controller {
    pub fn emulated(index: usize, receiver: emulation::Receiver) -> Self {
        Self {
            id: u32::MAX - index as u32,
            family: Family::DualSense,
            identity: format!("virtual-guitar:{index}:{:?}", receiver.model).into(),
            handle: Handle::Emulated(Box::new(receiver)),
        }
    }

    pub fn receiver_mut(&mut self) -> Option<&mut emulation::Receiver> {
        match &mut self.handle {
            Handle::Emulated(receiver) => Some(receiver),
            _ => None,
        }
    }

    pub fn open(id: u32, profiles: &Profiles) -> Option<Self> {
        let instance = SDL_JoystickID(id);
        // A drum kit owns its SDL instance, including when SDL also exposes
        // a standard gamepad mapping. A failed probe must not leak into it.
        if let Some(slot) = drum_slot(instance) {
            let (model, reader) = slot.open()?;
            eprintln!("[drums] id={id} XInput={slot:?} model={model:?}");
            return Some(Self {
                id,
                family: Family::Xbox,
                identity: format!("xinput-drums:{slot:?}:{model:?}").into(),
                handle: Handle::Drums(reader),
            });
        }
        // An explicit layout can also correct a clone using another model's USB ID.
        // Return one controller even when SDL recognizes a gamepad on the same ID.
        if let Some(mapping) = joystick::mapping(instance, profiles)
            && let Some(guitar) = joystick::Guitar::open(instance, mapping)
        {
            return Some(Self {
                id,
                family: Family::DualSense,
                identity: guitar.identity.clone(),
                handle: Handle::Mapped(Box::new(guitar)),
            });
        }
        if let Some((model, vendor, product)) = instrument_hid::receiver(instance) {
            use instrument_hid::Model;
            let handle = match model {
                Model::Guitar(guitar) => Reader::open(
                    instance,
                    vendor,
                    product,
                    Some(guitar),
                    crate::guitar::Player::default(),
                    move |player, bytes, now| player.push(guitar, bytes, now),
                )
                .map(|reader| Handle::Guitar(guitar.style(), reader)),
                Model::Drums(kit) => Reader::open(
                    instance,
                    vendor,
                    product,
                    None,
                    crate::usb_drums::Player::new(kit),
                    crate::usb_drums::Player::push,
                )
                .map(Handle::Drums),
            };
            let Some(handle) = handle else {
                eprintln!(
                    "[instrument] Cannot open id={id} model={model:?} USB={vendor:04x}:{product:04x}"
                );
                return None;
            };
            eprintln!("[instrument] id={id} model={model:?} USB={vendor:04x}:{product:04x}");
            return Some(Self {
                id,
                family: Family::DualSense,
                identity: format!("{vendor:04x}:{product:04x}:{model:?}").into(),
                handle,
            });
        }
        // SAFETY: SDL validates the instance ID and returns null on removal.
        let handle = NonNull::new(unsafe { SDL_OpenGamepad(SDL_JoystickID(id)) })?;
        // SAFETY: both properties come from the same owned open handle.
        let family = unsafe {
            classify(
                SDL_GetGamepadType(handle.as_ptr()),
                SDL_GetGamepadVendor(handle.as_ptr()),
            )
        };
        // SAFETY: copy the optional SDL-owned string before the next update.
        // The controller is open and GAMEPADS serializes every SDL call.
        let identity = unsafe {
            let pad = handle.as_ptr();
            let vendor = SDL_GetGamepadVendor(pad);
            let product = SDL_GetGamepadProduct(pad);
            let serial = SDL_GetGamepadSerial(pad);
            let serial = if serial.is_null() {
                ""
            } else {
                CStr::from_ptr(serial).to_str().unwrap_or("").trim()
            };
            format!("{vendor:04x}:{product:04x}:{family:?}:{serial}").into()
        };
        Some(Self {
            id,
            family,
            handle: Handle::Gamepad(handle),
            identity,
        })
    }

    pub fn clear_guitar_input(&mut self) {
        if let Handle::Mapped(guitar) = &mut self.handle {
            guitar.player = Default::default();
        }
    }

    pub fn sample_joystick(&mut self, now: std::time::Instant) {
        if let Handle::Mapped(guitar) = &mut self.handle {
            guitar.sample(now);
        }
    }

    pub fn guitar_style(&self) -> Option<input_prompts::guitar::Style> {
        match &self.handle {
            Handle::Guitar(style, _) => Some(*style),
            Handle::Mapped(_) => Some(Style::Generic),
            Handle::Emulated(receiver) => Some(receiver.model.style()),
            Handle::Gamepad(_) | Handle::Drums(_) => None,
        }
    }

    pub fn receiver_failed(&self) -> bool {
        match &self.handle {
            Handle::Guitar(_, reader) => !reader.connected(),
            Handle::Drums(reader) => !reader.connected(),
            _ => false,
        }
    }

    pub fn drum_lanes(&self) -> Option<[bool; 3]> {
        let Handle::Drums(reader) = &self.handle else {
            return None;
        };
        reader.with_state(|player| player.paired_lanes())
    }

    pub fn poll_drums(
        &self,
        targets: crate::drum_surface::Targets,
        playing: bool,
    ) -> Option<(u16, [bool; 3])> {
        let Handle::Drums(reader) = &self.handle else {
            return None;
        };
        reader.with_state(|player| (player.poll(targets, playing), player.paired_lanes()))
    }

    pub fn poll_guitar(&mut self) -> Option<crate::guitar::Snapshot> {
        match &mut self.handle {
            Handle::Guitar(_, reader) => {
                reader.with_state(|player| player.poll(std::time::Instant::now()))
            }
            Handle::Mapped(guitar) => Some(guitar.player.poll(std::time::Instant::now())),
            Handle::Emulated(receiver) => Some(receiver.poll(std::time::Instant::now())),
            Handle::Gamepad(_) | Handle::Drums(_) => None,
        }
    }

    pub fn read(&self) -> Option<Report> {
        let pad = match &self.handle {
            Handle::Gamepad(pad) => pad.as_ptr(),
            // As with MIDI, the SDK sees a carrier. Only a fresh guest poll
            // consumes the instrument queue. Startup also checks Start directly.
            Handle::Guitar(_, reader) => {
                return reader.with_state(|player| guitar_carrier(player.latest()));
            }
            Handle::Drums(reader) => {
                return reader.with_state(|player| Report {
                    status: 1,
                    buttons: if player.start() { 0x10 } else { 0 },
                    ..Default::default()
                });
            }
            Handle::Mapped(guitar) => {
                return guitar
                    .connected()
                    .then(|| guitar_carrier(guitar.player.latest()));
            }
            Handle::Emulated(receiver) => return Some(guitar_carrier(receiver.latest())),
        };
        // SAFETY: the handle remains open throughout this shared borrow.
        unsafe {
            if !SDL_GamepadConnected(pad) {
                return None;
            }
            let axis = |name| SDL_GetGamepadAxis(pad, name);
            Some(Report {
                status: 1,
                buttons: buttons(|name| SDL_GetGamepadButton(pad, name)),
                triggers: [
                    SDL_GAMEPAD_AXIS_LEFT_TRIGGER,
                    SDL_GAMEPAD_AXIS_RIGHT_TRIGGER,
                ]
                .map(|name| (axis(name).max(0) >> 7) as u8),
                sticks: [
                    axis(SDL_GAMEPAD_AXIS_LEFTX),
                    axis(SDL_GAMEPAD_AXIS_LEFTY).saturating_neg(),
                    axis(SDL_GAMEPAD_AXIS_RIGHTX),
                    axis(SDL_GAMEPAD_AXIS_RIGHTY).saturating_neg(),
                ],
            })
        }
    }

    pub fn rumble(&self, low: u16, high: u16) -> bool {
        let Handle::Gamepad(pad) = self.handle else {
            return false;
        };
        // SAFETY: the borrowed handle remains open. Zero speeds cancel the effect.
        unsafe { SDL_RumbleGamepad(pad.as_ptr(), low, high, u32::MAX) }
    }
}

fn guitar_carrier(snapshot: crate::guitar::Snapshot) -> Report {
    Report {
        status: 1,
        buttons: if snapshot.start() { 0x10 } else { 0 },
        ..Default::default()
    }
}

fn classify(kind: SDL_GamepadType, vendor: u16) -> Family {
    match kind {
        SDL_GAMEPAD_TYPE_PS3 | SDL_GAMEPAD_TYPE_PS4 | SDL_GAMEPAD_TYPE_PS5 => Family::DualSense,
        SDL_GAMEPAD_TYPE_UNKNOWN | SDL_GAMEPAD_TYPE_STANDARD if vendor == 0x054c => {
            Family::DualSense
        }
        _ => Family::Xbox,
    }
}

// XINPUT_GAMEPAD order, including the two reserved bits before ABXY.
fn buttons(pressed: impl Fn(SDL_GamepadButton) -> bool) -> u16 {
    use SDL_GamepadButton as Button;
    [
        (Button::DPAD_UP, 0x0001),
        (Button::DPAD_DOWN, 0x0002),
        (Button::DPAD_LEFT, 0x0004),
        (Button::DPAD_RIGHT, 0x0008),
        (Button::START, 0x0010),
        (Button::BACK, 0x0020),
        (Button::LEFT_STICK, 0x0040),
        (Button::RIGHT_STICK, 0x0080),
        (Button::LEFT_SHOULDER, 0x0100),
        (Button::RIGHT_SHOULDER, 0x0200),
        (Button::SOUTH, 0x1000),
        (Button::EAST, 0x2000),
        (Button::WEST, 0x4000),
        (Button::NORTH, 0x8000),
    ]
    .into_iter()
    .filter_map(|(key, bit)| pressed(key).then_some(bit))
    .fold(0, |bits, bit| bits | bit)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn controller_type_takes_precedence_over_vendor_fallback() {
        assert_eq!(classify(SDL_GAMEPAD_TYPE_PS5, 0), Family::DualSense);
        assert_eq!(
            classify(SDL_GAMEPAD_TYPE_STANDARD, 0x054c),
            Family::DualSense
        );
        assert_eq!(classify(SDL_GAMEPAD_TYPE_XBOXONE, 0x054c), Family::Xbox);
        assert_eq!(classify(SDL_GAMEPAD_TYPE_UNKNOWN, 0), Family::Xbox);
    }

    #[test]
    fn normalized_buttons_match_the_sdk_bit_layout() {
        assert_eq!(buttons(|_| true), 0xf3ff);
        assert_eq!(
            buttons(|button| matches!(button, SDL_GAMEPAD_BUTTON_SOUTH | SDL_GAMEPAD_BUTTON_START)),
            0x1010
        );
    }
}
