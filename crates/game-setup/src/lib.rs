//! Validation and transactional import of a user-supplied PS3 disc.
mod disc;
mod import;
mod iso9660;
#[cfg(any(windows, test))]
mod languages;

pub use disc::{Disc, verify_executable};
pub use import::install;
pub use ps3_disc::Edition;

#[cfg(windows)]
#[allow(unsafe_code)]
mod windows;
