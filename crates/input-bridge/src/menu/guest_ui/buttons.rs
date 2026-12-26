use super::super::layout::{ScreenKind, Target};
use super::super::slider::Slider;
use super::{Camera, Memory, sliders, word};

const BUTTON_OBJECT: u32 = 0x00ac_745c;
const BUTTON: u32 = 0x00ac_7300;
const OBJECT_OFFSET: u32 = 0x1f8;

// Membership, visibility and projected bounds come from the directory.
// The authored navigation links are for the D-pad. A pointer can address
// any visible button, even in a grid with wrapped or disconnected rows.
pub(super) fn read(
    memory: &Memory<'_>,
    directory: u32,
    active: &[u8],
    camera: &Camera,
    kind: ScreenKind,
) -> Option<(Vec<Target>, Vec<Slider>)> {
    let focus = word(active, 0x1f4)?;
    let mut targets = Vec::new();
    let entries = memory.entries(active)?;
    let mut tracks = Vec::new();
    let mut difficulties = [false; 4];
    for &(name, object) in &entries {
        // Part choices and difficulty buttons coexist in the same directory.
        // Hidden parent groups can leave the part buttons individually visible.
        if kind == ScreenKind::Difficulty {
            let key = memory.read::<12>(name)?;
            let Some(index) = ["easy.btn\0", "medium.btn\0", "hard.btn\0", "expert.btn\0"]
                .iter()
                .position(|name| key.starts_with(name.as_bytes()))
            else {
                continue;
            };
            if std::mem::replace(&mut difficulties[index], true) {
                return None;
            }
        }
        match memory.read::<4>(object).map(u32::from_be_bytes) {
            Some(sliders::SLIDER_OBJECT) if kind != ScreenKind::Difficulty => {
                tracks.push((name, object));
                continue;
            }
            Some(BUTTON_OBJECT) => {}
            _ => continue,
        }
        let address = object.checked_sub(OBJECT_OFFSET)?;
        let button = memory.read::<0x218>(address)?;
        if word(&button, 0)? != BUTTON || word(&button, 0x214)? != directory {
            return None;
        }
        if button[4] != 1 || word(&button, 0x100)? == 2 {
            continue;
        }
        match word(&button, 0x100)? {
            state @ (0 | 1) if (state == 1) == (address == focus) => {}
            _ => return None,
        }
        if let Some(target) = camera.target(memory, address, &button) {
            targets.push(target);
        }
    }
    targets.sort_unstable_by_key(|target| target.id);
    if targets.windows(2).any(|pair| pair[0].id == pair[1].id) {
        return None;
    }
    let sliders = sliders::read(memory, camera, directory, focus, &targets, &tracks);
    Some((targets, sliders))
}
