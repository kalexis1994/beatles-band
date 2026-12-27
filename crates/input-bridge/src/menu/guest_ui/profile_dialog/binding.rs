//! Both screens lend a button style. Only the autosave dialog lends its captions.
use super::super::{
    Memory, PANEL_DIRECTORY, active_screen, locale,
    stage::{BUTTON, Directory, LABEL, Property},
    word,
};
const SAVE_SCREEN: u32 = 0x00ab_c8b0;
const AUTOSAVE_NOTICE: u32 = 0x39;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Host {
    Autosave { message: u32 },
    Settings { language: [u8; 4] },
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::menu::guest_ui) struct Binding {
    screen: u32,
    pub(super) directory: u32,
    pub(super) source: u32,
    pub(super) parent: u32,
    pub(super) username: u32,
    pub(super) host: Host,
    pub(super) camera: u32,
}

impl Binding {
    pub(in crate::menu::guest_ui) fn read(memory: &Memory<'_>) -> Option<Self> {
        let (ui, screen, current) = active_screen(memory)?;
        let name = memory.read::<32>(word(&current, 0x18)?)?;
        let settings = match word(&current, 0)? {
            SAVE_SCREEN
                if name.starts_with(b"save_screen\0")
                    && word(&memory.read::<0x44>(screen)?, 0x40)? == AUTOSAVE_NOTICE =>
            {
                false
            }
            0xac3998 if name.starts_with(b"options_gameplay_screen\0") => true,
            _ => return None,
        };
        let panel = memory.read::<48>(word(&current, 0x30)?)?;
        let directory = word(&panel, 4)?;
        let dir = memory.read::<0x204>(directory)?;
        if word(&dir, 0)? != PANEL_DIRECTORY || word(&panel, 0x24)? != 1 {
            return None;
        }
        let components = Directory::read(memory, directory)?;
        let (button_name, player_name, caption_name) = if settings {
            ("hardcore_icon.btn", "gamertag.lbl", "gameplay_options.lbl")
        } else {
            ("option1.btn", "username.lbl", "msg.lbl")
        };
        let source = components.component(memory, button_name, BUTTON)?.base;
        let username = components.component(memory, player_name, LABEL)?.base;
        let caption = components.component(memory, caption_name, LABEL)?.base;
        for base in [source, username, caption] {
            if memory.read::<1>(base.checked_add(4)?)? != [1] {
                return None;
            }
        }
        let button = memory.read::<0x104>(source)?;
        let parent = word(&button, 0x4c)?;
        if word(&dir, 0x1f4)? != source || word(&button, 0x100)? != 1 || parent == 0 {
            return None;
        }
        let camera = match word(&dir, 0x200)? {
            0 => word(&ui, 0x34)?,
            other => other,
        };
        Some(Self {
            screen,
            directory,
            source,
            parent,
            username,
            host: if settings {
                Host::Settings {
                    language: locale::language(memory)?,
                }
            } else {
                Host::Autosave { message: caption }
            },
            camera,
        })
    }
}

impl Binding {
    pub(in crate::menu::guest_ui) fn captions(
        self,
        memory: &Memory<'_>,
        restore: u64,
        write: impl Fn(Property) -> bool,
    ) -> Option<u64> {
        let Host::Autosave { message } = self.host else {
            return None;
        };
        let token = (u64::from(self.username) << 32) | u64::from(message);
        if restore != 0 && restore != token {
            return None;
        }
        let current = u8::from(restore == 0);
        let next = 1 - current;
        for label in [self.username, message] {
            let bytes = memory.read::<0x258>(label)?;
            if word(&bytes, 0)? != LABEL
                || word(&bytes, 0x254)? != self.directory
                || bytes[4] != current
            {
                return None;
            }
        }
        let show = |label: u32, value| write(Property::new(label + 4, &[value]));
        if !show(self.username, next) {
            return None;
        }
        if !show(message, next) {
            show(self.username, current);
            return None;
        }
        Some(token)
    }
}
