//! JSON contract shared with the ISO inventory and the SDK cross-check.
use ps3_executable::{EntrySection, ExecutableHeader, LoadSegment, ThreadLocalStorage};
use serde_json::{Value, json};

fn load_segment(segment: &LoadSegment) -> Value {
    json!({
        "address": format!("{:#x}", segment.virtual_address),
        "flags": format!("{:#x}", segment.flags),
        "file_bytes": segment.file_bytes,
        "memory_bytes": segment.memory_bytes,
    })
}

fn entry_section(section: &EntrySection) -> Value {
    json!({
        "index": section.index,
        "address": format!("{:#x}", section.virtual_address),
        "size": section.size_bytes,
        "flags": format!("{:#x}", section.flags),
        "entry_offset": section.entry_offset_bytes,
    })
}

fn thread_local_storage(storage: &ThreadLocalStorage) -> Value {
    json!({
        "address": format!("{:#x}", storage.virtual_address),
        "file_bytes": storage.file_bytes,
        "memory_bytes": storage.memory_bytes,
    })
}

pub(crate) fn to_json(header: &ExecutableHeader) -> Value {
    json!({
        "format": "SELF / ELF64 big-endian",
        "machine": "PPC64",
        "e_entry": format!("{:#x}", header.entry_address),
        "section_count": header.section_count,
        "entry_section": header.entry_section.as_ref().map(entry_section),
        "tls": header.thread_local_storage.as_ref().map(thread_local_storage),
        "has_prx_param": header.has_prx_parameters,
        "encrypted_loads": header.encrypted_load_indices,
        "program_headers": header.program_header_count,
        "load_segments": header.load_segments.iter().map(load_segment).collect::<Vec<_>>(),
    })
}
