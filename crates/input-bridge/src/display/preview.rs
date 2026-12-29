//! The last confirmed settings remain authoritative until the user accepts
//! and the file is replaced. The presentation thread owns the deadline.
use super::{Display, Settings};
use std::time::{Duration, Instant};

pub(crate) const REVIEW_SECONDS: u8 = 15;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Decision {
    Keep,
    Revert,
}

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Phase {
    #[default]
    Idle,
    Applying {
        cancelled: bool,
    },
    Reviewing {
        candidate: Settings,
        deadline: Instant,
    },
    Accepted(Settings),
    Restoring,
    SafeMode,
}

impl Settings {
    fn changes_output(self, previous: Self) -> bool {
        self.resolution != previous.resolution
            || self.fullscreen != previous.fullscreen
            || self.hdr != previous.hdr
            || self.vsync != previous.vsync
    }
}

impl Display {
    pub(super) fn request(&mut self, candidate: Settings) {
        if candidate.changes_output(self.current) && self.vulkan_max_anisotropy.is_none() {
            self.preview = Phase::Applying { cancelled: false };
        }
        self.pending = Some(candidate);
    }

    pub fn preview_active(&self) -> bool {
        self.preview != Phase::Idle
    }

    pub fn remaining(&self, now: Instant) -> Option<u8> {
        let Phase::Reviewing { deadline, .. } = self.preview else {
            return None;
        };
        let left = deadline.checked_duration_since(now)?;
        if left.is_zero() {
            return None;
        }
        Some(
            (left.as_secs() + u64::from(left.subsec_nanos() != 0)).min(REVIEW_SECONDS.into()) as u8,
        )
    }

    pub fn decide(&mut self, decision: Decision, now: Instant) {
        match self.preview {
            Phase::Applying { .. } if decision == Decision::Revert => {
                // The renderer might already be applying the copied request.
                // Wait for that acknowledgement before replacing pending.
                self.preview = Phase::Applying { cancelled: true };
            }
            Phase::Reviewing {
                candidate,
                deadline,
            } if decision == Decision::Keep && now < deadline => {
                self.preview = Phase::Accepted(candidate);
            }
            Phase::Reviewing { .. } => self.restore(),
            _ => {}
        }
    }

    fn restore(&mut self) {
        self.preview = Phase::Restoring;
        self.pending = Some(self.current);
        self.saved = false;
    }

    /// Called even when no UI update or button event arrives.
    pub(super) fn advance(&mut self, now: Instant) -> Option<Settings> {
        match self.preview {
            Phase::Reviewing { deadline, .. } if now >= deadline => self.restore(),
            Phase::Accepted(candidate) => return Some(candidate),
            _ => {}
        }
        None
    }

    pub(super) fn finish_save(&mut self, candidate: Settings, success: bool) {
        self.failed = !success;
        self.saved = success;
        if success {
            self.current = candidate;
            self.preview = Phase::Idle;
        } else {
            self.restore();
        }
    }

    /// Consume the acknowledgement for a trial or rollback. Ordinary output
    /// requests and startup continue through the backend's regular path.
    pub(super) fn acknowledge(&mut self, success: bool, now: Instant) -> Option<Settings> {
        let applied = self.pending.take()?;
        if self.preview_result(applied, success, now) {
            return None;
        }
        self.failed = !success;
        success.then_some(applied)
    }

    fn preview_result(&mut self, applied: Settings, success: bool, now: Instant) -> bool {
        match self.preview {
            Phase::Applying { cancelled } => {
                if !success {
                    // The native adapter already restored the old buffers.
                    self.failed = true;
                    self.preview = Phase::Idle;
                } else if cancelled {
                    self.restore();
                } else {
                    self.preview = Phase::Reviewing {
                        candidate: applied,
                        deadline: now + Duration::from_secs(REVIEW_SECONDS.into()),
                    };
                }
            }
            Phase::Restoring if !success => {
                // The original HDR display may have disappeared. Try one
                // conservative windowed SDR mode without overwriting the file.
                self.failed = true;
                self.preview = Phase::SafeMode;
                self.pending = Some(Settings {
                    resolution: super::Resolution::Hd,
                    fullscreen: false,
                    show_performance: self.current.show_performance,
                    scene_resolution: self.current.scene_resolution,
                    ..Settings::default()
                });
            }
            Phase::Restoring => self.preview = Phase::Idle,
            Phase::SafeMode => {
                if success {
                    self.current = applied;
                }
                self.preview = Phase::Idle;
            }
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests;
