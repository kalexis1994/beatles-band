//! BLES00532 PPU entry points. Never dispatch code addresses from guest data.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) enum Action {
    #[default]
    None,
    Back,
    Focus {
        directory: u32,
        component: u32,
    },
    SelectRow {
        component: u32,
        index: u32,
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

#[derive(Default)]
#[repr(C)]
pub(crate) struct InputReport {
    buttons: u32,
    entry: u32,
    toc: u32,
    arguments: [u64; 3],
}

impl InputReport {
    pub(crate) fn pad(buttons: u16) -> Self {
        Self {
            buttons: buttons.into(),
            ..Self::default()
        }
    }
}

impl From<Action> for InputReport {
    fn from(action: Action) -> Self {
        // PanelDir::SetFocusComponent takes a Symbol for the direction.
        // A pointer move has no directional button. Use the game's empty symbol.
        const EMPTY_SYMBOL: u32 = 0x00a5_e3b0;
        let (entry, arguments) = match action {
            Action::None => return Self::default(),
            Action::Back => return Self::pad(input_prompts::controls::Button::Circle as u16),
            Action::Focus {
                directory,
                component,
            } => (
                0x0038_b538,
                [directory.into(), component.into(), EMPTY_SYMBOL.into()],
            ),
            Action::SelectRow { component, index } => {
                (0x0039_d5f0, [component.into(), index.into(), 0])
            }
            Action::Scroll { component, delta } => {
                (0x0039_d080, [component.into(), delta as i64 as u64, 0])
            }
            Action::Activate { component, player } => {
                (0x0039_5de0, [component.into(), player.into(), 0])
            }
        };
        Self {
            buttons: 0,
            entry,
            toc: 0x00ba_5f00,
            arguments,
        }
    }
}
