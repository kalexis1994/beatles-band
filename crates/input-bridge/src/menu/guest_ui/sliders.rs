//! BLES00532 audio pairs a focusable button with a separate UISlider.
//! The screen script owns the binding. Ignore unrecognized slider types.
use super::super::{layout::Target, slider::Slider};
use super::{Camera, Memory, projection::scalar, word};

pub(super) const SLIDER_OBJECT: u32 = 0x00af_623c;
const SLIDER: u32 = 0x00af_60b8;
const RND_DIR: u32 = 0x00af_b438;
const TRANS_ANIM: u32 = 0x00b0_0c84;

fn button_matches(memory: &Memory<'_>, row: u32, expected: &[u8]) -> Option<bool> {
    let address = u32::from_be_bytes(memory.read(row.checked_add(0x210)?)?);
    Some(memory.read::<24>(address)?.starts_with(expected))
}

fn binding(slider: &[u8]) -> Option<&'static [u8]> {
    match slider.split(|b| *b == 0).next()? {
        b"background.sld" => Some(b"background_music.btn\0"),
        b"crowd.sld" => Some(b"crowd.btn\0"),
        b"sfx.sld" => Some(b"sfx.btn\0"),
        b"voicechat.sld" => Some(b"voicechat.btn\0"),
        _ => None,
    }
}

// The handle translation has two 32-byte keys. Its x coordinates are
// local to the slider, independent of the currently displayed value.
fn travel(memory: &Memory<'_>, resource: u32) -> Option<[f32; 2]> {
    let owner = word(&memory.read::<32>(resource)?, 0x1c)?;
    let directory = memory.read::<12>(owner)?;
    if word(&directory, 0)? != RND_DIR {
        return None;
    }
    let (_, object) = memory
        .entries(&directory)?
        .into_iter()
        .find(|(address, _)| memory.read::<8>(*address).as_ref() == Some(b"pod.tnm\0"))?;
    let animation = memory.read::<0x54>(object.checked_sub(0x54)?)?;
    let begin = word(&animation, 0x2c)?;
    if word(&animation, 0)? != TRANS_ANIM || word(&animation, 0x30)?.checked_sub(begin)? != 64 {
        return None;
    }
    let keys = memory.read::<64>(begin)?;
    Some([scalar(&keys, 0)?, scalar(&keys, 32)?])
}

pub(super) fn read(
    memory: &Memory<'_>,
    camera: &Camera,
    directory: u32,
    focus: u32,
    rows: &[Target],
    tracks: &[(u32, u32)],
) -> Vec<Slider> {
    // All four controls normally share one animation in this snapshot.
    let mut cached = None;
    tracks
        .iter()
        .filter_map(|&(address, object)| {
            let button = binding(&memory.read::<24>(address)?)?;
            let row = rows
                .iter()
                .find(|row| button_matches(memory, row.id, button) == Some(true))?;
            let component = object.checked_sub(0x15c)?;
            let bytes = memory.read::<0x17c>(component)?;
            let current = word(&bytes, 0x150)?;
            let count = word(&bytes, 0x154)?;
            let stored = word(&bytes, 0x14c)?;
            let editing = focus == component;
            let valid_backup = if editing {
                stored < count
            } else {
                stored == u32::MAX
            };
            if word(&bytes, 0)? != SLIDER
                || word(&bytes, 0x178)? != directory
                || bytes[4] != 1
                || bytes[0x158] != 0
                || word(&bytes, 0x100)? != u32::from(editing)
                || !valid_backup
                || !(2..=64).contains(&count)
                || current >= count
            {
                return None;
            }
            let resource = word(&bytes, 0x130)?;
            let ends = match cached {
                Some((id, ends)) if id == resource => ends,
                _ => {
                    let ends = travel(memory, resource)?;
                    cached = Some((resource, ends));
                    ends
                }
            };
            project(camera, &bytes, row, component, ends, current, count - 1)
        })
        .collect()
}

fn project(
    camera: &Camera,
    bytes: &[u8],
    row: &Target,
    component: u32,
    ends: [f32; 2],
    current: u32,
    last: u32,
) -> Option<Slider> {
    let [[start, y], [end, other_y]] = camera.track(bytes, ends)?;
    // The touch area extends a tenth of the projected travel on each side.
    let half_height = (end - start) * (16. / 9.) * 0.1;
    if !(0.0..=1.).contains(&start)
        || !(start..=1.).contains(&end)
        || !(0.001..=0.05).contains(&half_height)
        || !(0.0..=1.).contains(&y)
        || (other_y - y).abs() > 0.001
        || (row.bounds.center_y() - y).abs() > half_height
    {
        return None;
    }
    Some(Slider {
        row: row.id,
        component,
        start,
        end,
        center_y: y,
        half_height,
        current,
        last,
    })
}
