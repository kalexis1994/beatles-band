//! Validation and transactional import of a user-supplied PS3 disc.
mod disc;
#[cfg(windows)]
mod disc_icon;
mod import;
mod iso9660;
#[cfg(any(windows, test))]
mod languages;
#[cfg(any(windows, test))]
mod user_cleanup;

pub use disc::Disc;
pub use import::install;
pub use ps3_disc::Edition;

#[cfg(windows)]
#[allow(unsafe_code)]
mod windows;
