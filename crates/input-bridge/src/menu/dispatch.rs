//! BLES00532 PPU entry points. Never dispatch code addresses from guest data.
use super::slider_message;
use input_prompts::controls::Button;

pub(super) trait Guest {
    fn call(&self, entry: u32, arguments: [u64; 4]) -> Option<u32>;
    fn word(&self, address: u32) -> Option<u32>;
    fn initialize(&self, address: u32, bytes: &[u8]) -> bool;
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) enum Action {
    #[default]
    None,
    Back,
    Confirm,
    SetSlider {
        component: u32,
        player: u32,
        target: u32,
    },
    Focus {
        directory: u32,
        component: u32,
    },
    Scroll {
        component: u32,
        delta: i32,
    },
    Activate {
        component: u32,
        player: u32,
    },
}

impl Action {
    // Direct UI calls run synchronously after releasing the input lock.
    // They leave the controller neutral, including on a rejected request.
    pub(super) fn dispatch(self, guest: &impl Guest) -> u16 {
        // PanelDir::SetFocusComponent takes a Symbol for the direction.
        // A pointer move has no directional button. Use the game's empty symbol.
        const EMPTY_SYMBOL: u32 = 0x00a5_e3b0;
        match self {
            Self::None => {}
            Self::Confirm => return Button::Cross as u16,
            Self::Back => return Button::Circle as u16,
            Self::SetSlider {
                component,
                player,
                target,
            } => {
                slider_message::seek(guest, component, player, target);
            }
            Self::Focus {
                directory,
                component,
            } => {
                guest.call(
                    0x0038_b538,
                    [directory.into(), component.into(), EMPTY_SYMBOL.into(), 0],
                );
            }
            Self::Scroll { component, delta } => {
                guest.call(0x0039_d080, [component.into(), delta as i64 as u64, 0, 0]);
            }
            Self::Activate { component, player } => {
                guest.call(0x0039_5de0, [component.into(), player.into(), 0, 0]);
            }
        }
        0
    }
}
