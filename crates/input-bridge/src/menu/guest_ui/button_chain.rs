use super::super::layout::Target;
use super::{Camera, Memory, word};

const BUTTON_OBJECT: u32 = 0x00ac_745c;
const BUTTON: u32 = 0x00ac_7300;
const OBJECT_OFFSET: u32 = 0x1f8;

struct Link {
    address: u32,
    down: u32,
    target: Option<Target>,
}

// Follow authored Down links, including disabled nodes. Never turn a gap,
// a cycle, or multiple independent groups into a guessed vertical list.
pub(super) fn read(
    memory: &Memory<'_>,
    directory: u32,
    active: &[u8],
    camera: &Camera,
) -> Option<Vec<Target>> {
    let focus = word(active, 0x1f4)?;
    let mut links = Vec::new();
    for (_, object) in memory.entries(active)? {
        if memory.read::<4>(object) != Some(BUTTON_OBJECT.to_be_bytes()) {
            continue;
        }
        let address = object.checked_sub(OBJECT_OFFSET)?;
        let button = memory.read::<0x218>(address)?;
        if word(&button, 0)? != BUTTON || word(&button, 0x214)? != directory || links.len() >= 64 {
            return None;
        }
        let target = match word(&button, 0x100)? {
            2 if address != focus => None,
            state @ (0 | 1) if (state == 1) == (address == focus) => {
                Some(camera.target(memory, address, &button)?)
            }
            _ => return None,
        };
        links.push(Link {
            address,
            down: word(&button, 0x11c)?,
            target,
        });
    }
    let mut next = links
        .iter()
        .find(|head| !links.iter().any(|link| link.down == head.address))?
        .address;
    let mut rows = Vec::new();
    while next != 0 {
        let index = links.iter().position(|link| link.address == next)?;
        let link = links.swap_remove(index);
        rows.extend(link.target);
        next = link.down;
    }
    links.is_empty().then_some(rows)
}
