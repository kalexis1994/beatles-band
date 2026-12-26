//! Read-only inspection of PS3 SELF metadata. Segment contents stay opaque.

mod binary_reader;
mod program_headers;
mod section_table;
mod self_header;

pub use binary_reader::HeaderError;
pub use program_headers::{LoadSegment, ThreadLocalStorage};
pub use section_table::EntrySection;
pub use self_header::{ExecutableHeader, read_executable_header};
