#[cfg(any(windows, target_os = "linux"))]
mod disc_boot;
mod game_layout;
mod legacy_import;
#[cfg(any(target_os = "linux", test))]
pub mod linux_startup;
mod user_data;
#[cfg(windows)]
mod windows_startup;

pub use game_layout::GameLayout;
