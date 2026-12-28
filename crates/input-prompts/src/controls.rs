//! Desktop reports and prompt source. Other ports never consume desktop events.
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Device {
    #[default]
    Keyboard = 1,
    Mouse = 2,
    Xbox = 3,
    DualSense = 4,
}

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u16)]
pub enum Button {
    Select = 1,
    Start = 8,
    Up = 16,
    Right = 32,
    Down = 64,
    Left = 128,
    LeftTrigger = 256,
    RightTrigger = 512,
    LeftBumper = 1024,
    RightBumper = 2048,
    Triangle = 4096,
    Circle = 8192,
    Cross = 16384,
    Square = 32768,
}

#[derive(Default)]
pub struct Controls {
    held: BTreeMap<u16, u16>,
    pending: u16,
    previous_report: u16,
    wheel_delta: i32,
    wheel_release: bool,
    pub active: Device,
}

impl Controls {
    pub fn press(&mut self, id: u16, device: Device, button: Button) {
        if self.held.insert(id, button as u16).is_none() {
            self.active = device;
            self.pending |= button as u16;
        }
    }

    pub fn release(&mut self, id: u16) {
        self.held.remove(&id);
    }

    pub fn wheel(&mut self, delta: i16) {
        self.wheel_delta = (self.wheel_delta + i32::from(delta)).clamp(-960, 960);
        if self.wheel_delta.abs() >= 120 {
            self.active = Device::Mouse;
        }
    }

    pub fn clear_desktop(&mut self) {
        self.held.clear();
        self.pending = 0;
        self.wheel_delta = 0;
        self.wheel_release = false;
    }

    /// Call once per fresh pad packet. A short click must survive one poll.
    pub fn read(&mut self, physical: u16) -> u16 {
        self.read_with_wheel(physical).0
    }

    /// Separate a wheel-only step from physical or keyboard navigation.
    /// A focused native list consumes the step instead of its pad equivalent.
    pub fn read_with_wheel(&mut self, physical: u16) -> (u16, Option<i32>) {
        self.read_report(physical, Device::Xbox)
    }

    /// The SDK supplies keyboard buttons in a pad packet on the reserved
    /// desktop port. Prompt selection follows the source of each new edge.
    pub fn read_report(&mut self, physical: u16, source: Device) -> (u16, Option<i32>) {
        let mut wheel = None;
        if physical & !self.previous_report != 0 {
            self.active = source;
        }
        self.previous_report = physical;
        let mut buttons = physical | std::mem::take(&mut self.pending);
        for held in self.held.values() {
            buttons |= *held;
        }
        if self.wheel_release {
            self.wheel_release = false;
        } else if self.wheel_delta.abs() >= 120 {
            if buttons == 0 {
                wheel = Some(-self.wheel_delta.signum())
            }
            buttons |= if self.wheel_delta > 0 {
                Button::Up
            } else {
                Button::Down
            } as u16;
            self.wheel_delta -= 120 * self.wheel_delta.signum();
            self.wheel_release = true;
        }
        (buttons, wheel)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn last_press_wins_even_with_another_device_held() {
        let mut state = Controls::default();
        state.read(1);
        assert_eq!(state.active, Device::Xbox);
        state.press(13, Device::Keyboard, Button::Cross);
        assert_eq!(state.read(1), 0x4001);
        assert_eq!(state.active, Device::Keyboard);
        state.press(4, Device::Mouse, Button::Start);
        state.release(4);
        assert_eq!(state.read(1), 0x4009);
        assert_eq!(state.read(1), 0x4001);
        assert_eq!(state.active, Device::Mouse);
        state.clear_desktop();
        assert_eq!(state.read(1), 1);
    }
    #[test]
    fn keyboard_packets_do_not_steal_focus_again_while_held() {
        let mut controls = Controls {
            active: Device::DualSense,
            ..Default::default()
        };
        controls.read_report(Button::Down as u16, Device::Keyboard);
        assert_eq!(controls.active, Device::Keyboard);
        controls.active = Device::Xbox;
        controls.read_report(Button::Down as u16, Device::Keyboard);
        assert_eq!(controls.active, Device::Xbox);
        controls.read_report(Button::Up as u16, Device::Keyboard);
        assert_eq!(controls.active, Device::Keyboard);
    }

    #[test]
    fn only_isolated_wheel_steps_can_be_routed_to_a_list() {
        let mut controls = Controls::default();
        controls.wheel(120);
        assert_eq!(controls.read_with_wheel(0), (Button::Up as u16, Some(-1)));
        assert_eq!(controls.read_with_wheel(0), (0, None));
        controls.wheel(-120);
        assert_eq!(controls.read_with_wheel(0), (Button::Down as u16, Some(1)));
        controls.read(0);
        controls.wheel(120);
        let cross = Button::Cross as u16;
        assert_eq!(
            controls.read_with_wheel(cross),
            (cross | Button::Up as u16, None)
        );
    }
    #[test]
    fn wheel_accumulates_high_resolution_steps_and_releases() {
        let mut state = Controls::default();
        state.wheel(-60);
        assert_eq!(state.read(0), 0);
        state.wheel(-180);
        assert_eq!(
            [state.read(0), state.read(0), state.read(0), state.read(0)],
            [64, 0, 64, 0]
        );
    }
}
