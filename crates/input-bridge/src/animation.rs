//! Time-based stepping for BLES00532's frame-counted visual effects.
#[allow(unsafe_code)]
mod bridge;
mod steps;
mod sustain;
mod timeline;

#[cfg(windows)]
pub(crate) use bridge::{set_timed_play, timed_play};
pub(crate) use timeline::RENDERER;
