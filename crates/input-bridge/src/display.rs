//! Host output settings never change the guest video mode or UI coordinates.
use serde::{Deserialize, Serialize};

mod canvas;
mod preview;
pub(crate) use preview::{Decision, REVIEW_SECONDS};
#[cfg(any(windows, target_os = "linux"))]
pub(crate) mod preferences;
#[cfg(target_os = "linux")]
mod vulkan;
pub(crate) use canvas::SceneResolution;
#[cfg(windows)]
pub(crate) mod output;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub(crate) enum Resolution {
    #[serde(rename = "1280x720")]
    Hd,
    #[serde(rename = "1600x900")]
    HdPlus,
    #[default]
    #[serde(rename = "1920x1080")]
    FullHd,
    #[serde(rename = "2560x1440")]
    Qhd,
    #[serde(rename = "3840x2160")]
    Uhd,
}

impl Resolution {
    pub fn size(self) -> [u32; 2] {
        match self {
            Self::Hd => [1280, 720],
            Self::HdPlus => [1600, 900],
            Self::FullHd => [1920, 1080],
            Self::Qhd => [2560, 1440],
            Self::Uhd => [3840, 2160],
        }
    }

    fn cycle(self, forward: bool) -> Self {
        let modes = [Self::Hd, Self::HdPlus, Self::FullHd, Self::Qhd, Self::Uhd];
        let current = modes.iter().position(|r| *r == self).unwrap_or_default();
        modes[(current + if forward { 1 } else { modes.len() - 1 }) % modes.len()]
    }
}

mod frame_limit;
mod graphics;
pub(crate) use frame_limit::FrameLimit;
mod reconstruction;
pub(crate) use graphics::{Anisotropy, AntiAliasing, SceneQuality};
pub(crate) use reconstruction::{Reconstruction, ScalingProfile};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub(crate) struct Settings {
    #[serde(default)]
    pub scene_quality: SceneQuality,
    #[serde(default)]
    pub reconstruction: Reconstruction,
    #[serde(default)]
    pub scaling_profile: ScalingProfile,
    #[serde(default)]
    pub scene_resolution: SceneResolution,
    pub resolution: Resolution,
    pub fullscreen: bool,
    pub hdr: bool,
    pub vsync: bool,
    #[serde(
        default,
        alias = "uncapped_gameplay",
        deserialize_with = "frame_limit::deserialize"
    )]
    pub frame_limit: FrameLimit,
    // The panel owns performance.json, including the mode selected with F9.
    #[serde(skip)]
    pub show_performance: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            scene_quality: SceneQuality::default(),
            reconstruction: Reconstruction::Off,
            scaling_profile: ScalingProfile::default(),
            scene_resolution: SceneResolution::default(),
            resolution: Resolution::FullHd,
            fullscreen: true,
            hdr: false,
            vsync: true,
            frame_limit: FrameLimit::default(),
            show_performance: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Control {
    Mode,
    Resolution,
    SceneResolution,
    SceneQuality,
    AntiAliasing,
    Reconstruction,
    ScalingProfile,
    Anisotropy,
    EnhancedFocus,
    SmoothGradients,
    Hdr,
    Vsync,
    FrameLimit,
    ShowPerformance,
    Apply,
}

impl Control {
    pub const SELECTORS: usize = 10;

    /// Stable action slots, independent of row order and the active tab.
    pub fn selector(self) -> Option<usize> {
        match self {
            Self::Mode => Some(0),
            Self::Resolution => Some(1),
            Self::SceneQuality => Some(2),
            Self::AntiAliasing => Some(3),
            Self::Anisotropy => Some(4),
            Self::EnhancedFocus => Some(5),
            Self::Reconstruction => Some(6),
            Self::ScalingProfile => Some(7),
            Self::SceneResolution => Some(8),
            Self::FrameLimit => Some(9),
            _ => None,
        }
    }

    pub fn check(self, draft: Settings) -> Option<(usize, bool)> {
        match self {
            Self::Hdr => Some((0, draft.hdr)),
            Self::Vsync => Some((1, draft.vsync)),
            Self::ShowPerformance => Some((2, draft.show_performance)),
            Self::SmoothGradients => Some((3, draft.scene_quality.filters().smooth_gradients)),
            _ => None,
        }
    }
}

#[derive(Default)]
pub(crate) struct Display {
    /// Last accepted preferences. The physical canvas lives until the next startup.
    pub current: Settings,
    pub active_scene_resolution: SceneResolution,
    pub scene_resolution_locked: bool,
    pub available: bool,
    /// The Vulkan device reports zero when sampler anisotropy is unavailable.
    pub vulkan_max_anisotropy: Option<u32>,
    pub reconstruction_support: u32,
    #[cfg(windows)]
    deferred_reconstruction: Option<Reconstruction>,
    pub hdr_available: bool,
    pub pending: Option<Settings>,
    preview: preview::Phase,
    pub failed: bool,
    pub saved: bool,
}

impl Display {
    pub fn change(&mut self, draft: &mut Settings, control: Control, forward: bool) {
        if self.pending.is_some() || self.preview_active() {
            return;
        }
        self.failed = false;
        self.saved = false;
        match control {
            Control::Mode => draft.fullscreen = !draft.fullscreen,
            Control::Resolution => draft.resolution = draft.resolution.cycle(forward),
            Control::SceneResolution if !self.scene_resolution_locked => {
                draft.scene_resolution = draft.scene_resolution.cycle(forward);
            }
            Control::SceneResolution => {}
            Control::SceneQuality => draft.scene_quality = draft.scene_quality.cycle(forward),
            Control::AntiAliasing => draft
                .scene_quality
                .edit(|filters| filters.anti_aliasing = filters.anti_aliasing.cycle(forward)),
            Control::Reconstruction => {
                draft.reconstruction = draft
                    .reconstruction
                    .cycle(self.reconstruction_support, forward)
            }
            Control::ScalingProfile => draft.scaling_profile = draft.scaling_profile.cycle(forward),
            Control::Anisotropy => draft.scene_quality.edit(|filters| {
                filters.anisotropy = filters
                    .anisotropy
                    .cycle_supported(forward, self.vulkan_max_anisotropy.unwrap_or(16))
            }),
            Control::EnhancedFocus => draft
                .scene_quality
                .edit(|filters| filters.enhanced_focus = !filters.enhanced_focus),
            Control::SmoothGradients => draft
                .scene_quality
                .edit(|filters| filters.smooth_gradients = !filters.smooth_gradients),
            Control::Hdr if self.hdr_available => draft.hdr = !draft.hdr,
            Control::Hdr => {}
            Control::Vsync => draft.vsync = !draft.vsync,
            Control::FrameLimit => draft.frame_limit = draft.frame_limit.cycle(forward),
            Control::ShowPerformance => draft.show_performance = !draft.show_performance,
            Control::Apply => {
                draft.hdr &= self.hdr_available;
                self.request(*draft);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drafts_do_not_change_output_and_unsupported_hdr_cannot_be_requested() {
        let mut display = Display::default();
        let mut draft = display.current;
        display.change(&mut draft, Control::Resolution, true);
        display.change(&mut draft, Control::Mode, true);
        display.change(&mut draft, Control::Hdr, true);
        assert_eq!(display.current, Settings::default());
        assert_eq!(draft.resolution.size(), [2560, 1440]);
        assert!(!draft.hdr);
        assert!(display.current.fullscreen);
        assert!(!draft.fullscreen);
        assert!(display.pending.is_none());
        display.change(&mut draft, Control::Apply, true);
        assert_eq!(display.pending, Some(draft));
        let bytes = serde_json::to_vec(&draft).unwrap();
        assert_eq!(serde_json::from_slice::<Settings>(&bytes).unwrap(), draft);
        assert!(serde_json::from_str::<Resolution>(r#""99999x0""#).is_err());
    }

    #[test]
    fn new_profiles_start_fullscreen_and_saved_windowed_profiles_stay_windowed() {
        let initial = Settings::default();
        assert!(initial.fullscreen);
        let saved: Settings = serde_json::from_str(
            r#"{"resolution":"1920x1080","fullscreen":false,"hdr":false,"vsync":true}"#,
        )
        .unwrap();
        assert!(!saved.fullscreen);
    }

    #[test]
    fn existing_display_files_keep_their_values_and_gain_scene_quality() {
        let saved: Settings = serde_json::from_str(
            r#"{"resolution":"1280x720","fullscreen":true,"hdr":true,"vsync":false}"#,
        )
        .unwrap();
        assert_eq!(saved.reconstruction, Reconstruction::Off);
        assert_eq!(saved.scene_resolution, SceneResolution::FullHd);
        assert_eq!(saved.scene_quality, SceneQuality::High);
        assert!(saved.hdr && saved.fullscreen && !saved.vsync);
        assert_eq!(saved.frame_limit, FrameLimit::Unlimited);
        let mut display = Display::default();
        let mut draft = saved;
        display.change(&mut draft, Control::SceneQuality, true);
        assert_eq!(draft.scene_quality, SceneQuality::Classic);
        display.change(&mut draft, Control::SceneQuality, true);
        assert_eq!(draft.scene_quality, SceneQuality::Balanced);
        display.change(&mut draft, Control::SceneQuality, false);
        assert_eq!(draft.scene_quality, SceneQuality::Classic);
        assert_eq!(display.current.scene_quality, SceneQuality::High);
        display.change(&mut draft, Control::Apply, true);
        assert_eq!(display.pending, Some(draft));
        assert_eq!(
            serde_json::from_slice::<Settings>(&serde_json::to_vec(&draft).unwrap()).unwrap(),
            draft
        );
    }

    #[test]
    fn individual_filters_round_trip_and_restore_named_presets() {
        let mut display = Display::default();
        let mut draft = display.current;
        for (control, constants, anisotropy) in [
            (Control::AntiAliasing, [0., 1., 1.], Anisotropy::X16),
            (Control::Anisotropy, [2., 1., 1.], Anisotropy::Native),
            (Control::EnhancedFocus, [2., 0., 1.], Anisotropy::X16),
            (Control::SmoothGradients, [2., 1., 0.], Anisotropy::X16),
        ] {
            display.change(&mut draft, control, true);
            let SceneQuality::Custom(filters) = draft.scene_quality else {
                panic!("expected custom settings")
            };
            assert_eq!(filters.shader_controls(), constants);
            assert_eq!(filters.anisotropy, anisotropy);
            let bytes = serde_json::to_vec(&draft).unwrap();
            assert_eq!(serde_json::from_slice::<Settings>(&bytes).unwrap(), draft);
            display.change(&mut draft, control, false);
            assert_eq!(draft, display.current);
        }
        for (profile, name, constants) in [
            (SceneQuality::Classic, "classic", [0., 0., 0.]),
            (SceneQuality::Balanced, "balanced", [1., 0., 1.]),
            (SceneQuality::High, "high", [2., 1., 1.]),
        ] {
            assert_eq!(serde_json::to_value(profile).unwrap(), name);
            assert_eq!(profile.filters().shader_controls(), constants);
        }
    }

    #[test]
    fn resolution_cycles_in_both_directions() {
        assert_eq!(Resolution::Hd.cycle(false), Resolution::Uhd);
        assert_eq!(Resolution::Uhd.cycle(true), Resolution::Hd);
    }
}
