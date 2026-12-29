//! Signed Windows releases. The only installable asset belongs to this project.
mod manifest;
pub mod offers;
#[cfg(windows)]
pub mod service;
mod staging;
#[cfg(windows)]
mod transport;
pub use manifest::{CURRENT, MAX_METADATA, MSI_NAME, REPOSITORY, Release, verify};
pub use staging::{digest, stage};

/// Only the verified offer's version and size are exposed to the UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    pub version: String,
    pub bytes: u64,
    pub ready: bool,
    pub installed: bool,
}
