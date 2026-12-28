//! Only verified interleaved formats reach this cache. Compare the full
//! mapped span and ordered references, including the per-draw base index.
use super::super::mesh_cache::MeshCache;
use super::{Attribute, Record, VertexRef, unpack};
use std::{cell::RefCell, mem::MaybeUninit};

#[derive(Clone, Copy, Hash, Eq, PartialEq)]
struct Layout {
    address: usize,
    first: u32,
    mask: u32,
}

struct Snapshot {
    records: Box<[Record]>,
    references: Box<[VertexRef]>,
    attributes: Box<[Attribute]>,
}

thread_local! {
    static MESHES: RefCell<MeshCache<Layout, Snapshot>> =
        RefCell::new(MeshCache::new(32 << 20));
}

pub(super) fn unpack_cached<const MASK: u32>(
    source: &[Record],
    first: u32,
    refs: &[VertexRef],
    output: &mut [MaybeUninit<Attribute>],
) -> bool {
    if refs.len() < 96 || refs.len() > 65536 || source.len() > refs.len() * 2 {
        return unpack::<MASK>(source, first, refs, output);
    }
    let layout = Layout {
        address: source.as_ptr() as usize,
        first,
        mask: MASK,
    };
    MESHES.with_borrow_mut(|cache| {
        if let Some(mesh) = cache.get(layout)
            && mesh.records.as_ref() == source
            && mesh.references.as_ref() == refs
            && output.len() == mesh.attributes.len()
        {
            output.write_copy_of_slice(&mesh.attributes);
            return true;
        }
        if !unpack::<MASK>(source, first, refs, output) {
            return false;
        }
        // SAFETY: successful decoding fills every validated attribute slot.
        let attributes = unsafe { output.assume_init_ref() };
        let bytes = size_of_val(source) + size_of_val(refs) + size_of_val(attributes);
        cache.insert(
            layout,
            bytes,
            Snapshot {
                records: source.into(),
                references: refs.into(),
                attributes: attributes.into(),
            },
        );
        true
    })
}
