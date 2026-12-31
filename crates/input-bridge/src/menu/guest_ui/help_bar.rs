//! The global help bar belongs to a single screen. The pause overlay
//! shares it with the song underneath.
use super::super::layout::{ScreenKind, Target};
use super::{Camera, Memory, PANEL_DIRECTORY, word};
use input_prompts::controls::Button;

#[derive(Default)]
struct Prompt {
    group: u32,
    caption: u32,
    icons: [u32; 2],
}

impl Prompt {
    fn target(&self, memory: &Memory<'_>, camera: &Camera, action: Button) -> Option<Target> {
        let group = memory.read::<21>(self.group.checked_sub(0x170)?)?;
        if word(&group, 0)? != 0x00af_c868 || group[20] != 1 {
            return None;
        }
        let label = |object: u32| {
            let address = object.checked_sub(0x238)?;
            let component = memory.read::<0x14c>(address)?;
            if word(&component, 0)? != 0x00ab_ae48 || component[4] != 1 {
                return None;
            }
            camera.target(memory, address, &component)
        };
        let mut caption = label(self.caption)?;
        if let Some(icon) = self.icons.into_iter().find_map(label) {
            caption.bounds = caption.bounds.union(icon.bounds);
        }
        caption.action = Some(action);
        Some(caption)
    }
}

pub(super) fn read(
    memory: &Memory<'_>,
    panel: u32,
    screen: u32,
    kind: ScreenKind,
    default_camera: u32,
    viewport: Option<[f32; 2]>,
) -> Option<Vec<Target>> {
    let help = memory.read::<0x8c>(panel)?;
    if word(&help, 0)? != 0x00ab_817c {
        return None;
    }
    let owner = word(&help, 0x88)?;
    if owner != screen
        && !(kind == ScreenKind::Pause
            && super::screen_kind(memory, &memory.read(owner)?) == ScreenKind::Gameplay)
    {
        return None;
    }
    let directory = memory.read::<12>(word(&help, 4)?)?;
    if word(&directory, 0)? != PANEL_DIRECTORY {
        return None;
    }
    let mut confirm = Prompt::default();
    let mut cancel = Prompt::default();
    for (name, object) in memory.entries(&directory)? {
        let Some(bytes) = memory.read::<24>(name) else {
            continue;
        };
        match bytes.split(|b| *b == 0).next()? {
            b"confirm.grp" => confirm.group = object,
            b"cancel.grp" => cancel.group = object,
            b"confirm_text.lbl" => confirm.caption = object,
            b"cancel_text.lbl" => cancel.caption = object,
            b"confirm_icon_fret.lbl" => confirm.icons[0] = object,
            b"cancel_icon_fret.lbl" => cancel.icons[0] = object,
            b"confirm_icon_vocal.lbl" => confirm.icons[1] = object,
            b"cancel_icon_vocal.lbl" => cancel.icons[1] = object,
            _ => {}
        }
    }
    // The shared help panel follows the output's active safe area, even on
    // screens where the selectable components use a separate camera.
    let camera = Camera::read(memory, default_camera)?.with_viewport(viewport);
    Some(
        [(confirm, Button::Cross), (cancel, Button::Circle)]
            .into_iter()
            .filter_map(|(prompt, action)| prompt.target(memory, &camera, action))
            .collect(),
    )
}

// A panel with no usable rows (e.g. unavailable devices or a read-only
// detail column) can still expose a screen-owned Back action.
pub(super) fn back_only(
    screen: u32,
    directory: u32,
    mut prompts: Vec<Target>,
) -> Option<super::Layout> {
    prompts.retain(|prompt| matches!(prompt.action, Some(Button::Circle)));
    (!prompts.is_empty()).then_some(super::Layout {
        screen,
        directory,
        prompts,
        ..super::Layout::default()
    })
}
