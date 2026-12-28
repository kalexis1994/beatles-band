//! BLES00532 SongSelectPanel animates scroll.mesh along its local Y axis.
//! Its origin is the leading edge and its local sphere center is halfway
//! down the thumb. The game scales it by NumDisplay / NumData.
use super::{Camera, Memory, projection::vector, word};
use crate::menu::{layout::ListWindow, scroll::ScrollBar};

pub(super) fn read(
    memory: &Memory<'_>,
    camera: &Camera,
    directory: u32,
    active: &[u8],
    window: ListWindow,
) -> Option<ScrollBar> {
    if window.count <= window.slots || window.first > window.count - window.slots {
        return None;
    }
    let list = memory.read::<0x2cc>(window.component)?;
    let owner = window.component.checked_add(0x2ac)?;
    if word(&list, 0x2ac)? != 0xacb190
        || word(&list, 0x2b8)? != owner
        || memory.read::<9>(word(&list, 0x2c4)?)? != *b"song.lst\0"
        || word(&list, 0x2c8)? != directory
    {
        return None;
    }
    let mut meshes = memory
        .entries(active)?
        .into_iter()
        .filter(|&(name, _)| memory.read::<12>(name) == Some(*b"scroll.mesh\0"));
    let (name, address) = meshes.next()?;
    let mesh = memory.read::<0x104>(address)?;
    if meshes.next().is_some()
        || word(&mesh, 0)? != 0xb04754
        || word(&mesh, 12)? != address
        || word(&mesh, 0x18)? != name
        || word(&mesh, 0x1c)? != directory
        || word(&mesh, 0x28)? != 0xb04648
        || mesh[0x2c] != 1
    {
        return None;
    }
    let origin = vector(&mesh, 0xf8)?;
    let axis = vector(&mesh, 0xd8)?;
    let center = vector(&mesh, 0x3c)?[0];
    let [x, top] = camera.project(origin)?;
    let bottom = camera.project(std::array::from_fn(|i| origin[i] + axis[i] * 2. * center))?[1];
    let middle = camera.project(vector(&list, 0xd0)?)?[0];
    ScrollBar::from_thumb(
        middle,
        x,
        top,
        bottom,
        window,
        word(&list, 0x1a0)?,
        word(&list, 0x1a8)?,
    )
}
