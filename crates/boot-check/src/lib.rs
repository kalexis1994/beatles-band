mod game_layout;
#[cfg(any(target_os = "linux", test))]
pub mod linux_startup;
#[cfg(windows)]
mod windows_startup;

pub use game_layout::GameLayout;
