//! Process-local SDL joystick with no built-in guitar mapping. The device
//! stays open so the first press works even before it has a player port.
use super::super::usb_layout::{Layout, Signal, Strum};
use sdl3_sys::everything::*;

pub(in crate::gamepads) struct VirtualGuitar {
    pub id: SDL_JoystickID,
    pub layout: Layout,
}

impl VirtualGuitar {
    pub fn attach(layout: Layout) -> Option<Self> {
        let desc = SDL_VirtualJoystickDesc {
            version: size_of::<SDL_VirtualJoystickDesc>() as u32,
            r#type: SDL_JOYSTICK_TYPE_GUITAR.0 as u16,
            vendor_id: 0xfeed,
            product_id: layout.product,
            name: layout.name.as_ptr(),
            nbuttons: layout.button_count(),
            nhats: u16::from(matches!(layout.strum, Strum::Hat)),
            naxes: layout.axis_count(),
            ..Default::default()
        };
        // SAFETY: the name has static storage and SDL copies the descriptor.
        // Hold exactly one reference until teardown, even during hotplug tests.
        unsafe {
            let id = SDL_AttachVirtualJoystick(&desc);
            if id.0 == 0 {
                return None;
            }
            if SDL_OpenJoystick(id).is_null() {
                SDL_DetachVirtualJoystick(id);
                return None;
            }
            let device = Self { id, layout };
            // The editor calibrates from the first sample after opening.
            if !device.bend(0) {
                return None;
            }
            super::update();
            Some(device)
        }
    }

    pub fn bend(&self, travel: u8) -> bool {
        self.set_travel("whammy", travel)
    }

    pub fn send(&self, action: &str, down: bool) -> bool {
        self.set_travel(action, if down { 255 } else { 0 })
    }

    pub fn set_travel(&self, action: &str, travel: u8) -> bool {
        let Some(signal) = self.layout.signal(action, travel) else {
            return false;
        };
        // SAFETY: the fixture owns an open reference. The descriptor and
        // control indices come from the same layout. Access is serialized.
        unsafe {
            let pad = SDL_GetJoystickFromID(self.id);
            if pad.is_null() {
                return false;
            }
            match signal {
                Signal::Button(index, down) => {
                    SDL_SetJoystickVirtualButton(pad, index.into(), down)
                }
                Signal::Hat(direction) => SDL_SetJoystickVirtualHat(
                    pad,
                    0,
                    match direction {
                        1 => SDL_HAT_UP,
                        -1 => SDL_HAT_DOWN,
                        _ => SDL_HAT_CENTERED,
                    },
                ),
                Signal::Axis(index, value) => SDL_SetJoystickVirtualAxis(pad, index.into(), value),
            }
        }
    }
}

impl Drop for VirtualGuitar {
    fn drop(&mut self) {
        // SAFETY: balance the successful open and remove only our virtual ID.
        unsafe {
            let pad = SDL_GetJoystickFromID(self.id);
            if !pad.is_null() {
                SDL_CloseJoystick(pad);
            }
            SDL_DetachVirtualJoystick(self.id);
        }
    }
}
