//! Process-local SDL joystick with no built-in guitar mapping. The device
//! stays open so the first press works even before it has a player port.
use sdl3_sys::everything::*;

pub(in crate::gamepads) struct VirtualGuitar(pub SDL_JoystickID);

impl VirtualGuitar {
    pub fn attach() -> Option<Self> {
        let desc = SDL_VirtualJoystickDesc {
            version: size_of::<SDL_VirtualJoystickDesc>() as u32,
            r#type: SDL_JOYSTICK_TYPE_GUITAR.0 as u16,
            vendor_id: 0xfeed,
            product_id: 0x5522,
            name: c"Five-Fret USB Guitar".as_ptr(),
            nbuttons: 7,
            nhats: 1,
            naxes: 1,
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
            Some(Self(id))
        }
    }

    pub fn send(&self, action: &str, down: bool) -> bool {
        // SAFETY: the fixture owns an open reference. Only this virtual
        // instance is addressed and the registry serializes access with drop.
        unsafe {
            let pad = SDL_GetJoystickFromID(self.0);
            if pad.is_null() {
                return false;
            }
            match action {
                "up" | "down" => SDL_SetJoystickVirtualHat(
                    pad,
                    0,
                    if !down {
                        0
                    } else if action == "up" {
                        SDL_HAT_UP
                    } else {
                        SDL_HAT_DOWN
                    },
                ),
                "whammy" => SDL_SetJoystickVirtualAxis(pad, 0, if down { i16::MAX } else { 0 }),
                _ => {
                    let button = match action {
                        "green" => 4,
                        "red" => 0,
                        "yellow" => 2,
                        "blue" => 1,
                        "orange" => 3,
                        "start" => 5,
                        "select" => 6,
                        _ => return false,
                    };
                    SDL_SetJoystickVirtualButton(pad, button, down)
                }
            }
        }
    }
}

impl Drop for VirtualGuitar {
    fn drop(&mut self) {
        // SAFETY: balance the successful open and remove only our virtual ID.
        unsafe {
            let pad = SDL_GetJoystickFromID(self.0);
            if !pad.is_null() {
                SDL_CloseJoystick(pad);
            }
            SDL_DetachVirtualJoystick(self.0);
        }
    }
}
