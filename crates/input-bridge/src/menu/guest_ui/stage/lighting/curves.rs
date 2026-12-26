//! Each BLES00532 stage trigger owns one animation reference. The script
//! addresses its Hmx::Object subobject, while StopAnimation takes the base.
use super::{COLUMNS, Memory, UI_TRIGGER, word};

const ANIMATION_REFERENCE: u32 = 0x00af_6a18;
const PROP_ANIM: u32 = 0x00af_f414;
const PROP_ANIM_OBJECT: u32 = 0x00af_f4b8;
pub(super) const OBJECT_OFFSET: u32 = 0x1c;

pub(super) fn resolve(
    memory: &Memory<'_>,
    directory: u32,
    triggers: &[[u32; 2]; COLUMNS],
) -> Option<[[u32; 2]; COLUMNS]> {
    let mut curves = [[0; 2]; COLUMNS];
    for (column, pair) in triggers.iter().enumerate() {
        for (direction, &trigger) in pair.iter().enumerate() {
            let header = memory.read::<48>(trigger)?;
            let node = word(&header, 0x28)?;
            if word(&header, 0)? != UI_TRIGGER
                || word(&header, 12)? != trigger
                || word(&header, 28)? != directory
                || word(&header, 0x2c)? != node
            {
                return None;
            }
            let reference = memory.read::<20>(node)?;
            let head = trigger.checked_add(0x28)?;
            if word(&reference, 0)? != head
                || word(&reference, 4)? != head
                || word(&reference, 8)? != ANIMATION_REFERENCE
                || word(&reference, 12)? != trigger
            {
                return None;
            }
            let base = word(&reference, 16)?;
            let animation = memory.read::<60>(base)?;
            if word(&animation, 0)? != PROP_ANIM
                || word(&animation, 0x1c)? != PROP_ANIM_OBJECT
                || word(&animation, 0x28)? != base.checked_add(OBJECT_OFFSET)?
                || word(&animation, 0x38)? != directory
            {
                return None;
            }
            let name = memory.read::<20>(word(&animation, 0x34)?)?;
            let suffix = name.strip_prefix(b"match_curves")?;
            let extension: &[u8] = if direction == 0 {
                b"R.anim\0"
            } else {
                b".anim\0"
            };
            if suffix[0] != b'1' + column as u8 || !suffix[1..].starts_with(extension) {
                return None;
            }
            curves[column][direction] = base;
        }
    }
    Some(curves)
}
