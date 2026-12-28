//! A preset represents an exact set of filters. Store the individual
//! choices only when they differ from every named preset.
use serde::{Deserialize, Serialize};

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum AntiAliasing {
    Off,
    Standard,
    High,
}

impl AntiAliasing {
    pub(super) fn cycle(self, forward: bool) -> Self {
        match (self, forward) {
            (Self::Off, true) | (Self::High, false) => Self::Standard,
            (Self::Standard, true) | (Self::Off, false) => Self::High,
            (Self::High, true) | (Self::Standard, false) => Self::Off,
        }
    }
}

/// Zero preserves the original Classic sampler policy on Vulkan.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Anisotropy {
    X4,
    X8,
    X16,
    Native,
}

impl Anisotropy {
    pub(super) fn limited_to(self, maximum: u32) -> Self {
        match (self, maximum) {
            (Self::Native, _) | (_, 0..=3) => Self::Native,
            (Self::X4, _) | (_, 4..=7) => Self::X4,
            (Self::X8, _) | (_, 8..=15) => Self::X8,
            _ => Self::X16,
        }
    }

    pub(super) fn cycle_supported(self, forward: bool, maximum: u32) -> Self {
        let mut next = self.cycle(forward);
        while next.limited_to(maximum) != next {
            next = next.cycle(forward);
        }
        next
    }

    pub(super) fn cycle(self, forward: bool) -> Self {
        match (self, forward) {
            (Self::Native, true) | (Self::X8, false) => Self::X4,
            (Self::X4, true) | (Self::X16, false) => Self::X8,
            (Self::X8, true) | (Self::Native, false) => Self::X16,
            (Self::X16, true) | (Self::X4, false) => Self::Native,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub(crate) struct Filters {
    pub anti_aliasing: AntiAliasing,
    pub anisotropy: Anisotropy,
    pub enhanced_focus: bool,
    pub smooth_gradients: bool,
}

impl Filters {
    /// YZW of the buffered fragment constants. X belongs to the guest.
    #[cfg(any(windows, test))]
    pub fn shader_controls(self) -> [f32; 3] {
        [
            self.anti_aliasing as u32 as f32,
            u8::from(self.enhanced_focus) as f32,
            u8::from(self.smooth_gradients) as f32,
        ]
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum SceneQuality {
    Classic,
    Balanced,
    #[default]
    High,
    Custom(Filters),
}

impl SceneQuality {
    /// Older Vulkan profiles saved the desktop preset while always using
    /// 4x. Only custom settings carry a user-selected Vulkan filter.
    #[cfg(any(target_os = "linux", test))]
    pub(super) fn for_vulkan(self, max_anisotropy: u32) -> Self {
        let requested = match self {
            Self::Custom(filters) => filters.anisotropy,
            _ => Anisotropy::X4,
        };
        let mut quality = Self::Classic;
        quality.edit(|filters| filters.anisotropy = requested.limited_to(max_anisotropy));
        quality
    }

    pub fn filters(self) -> Filters {
        match self {
            Self::Classic => Filters {
                anti_aliasing: AntiAliasing::Off,
                anisotropy: Anisotropy::X4,
                enhanced_focus: false,
                smooth_gradients: false,
            },
            Self::Balanced => Filters {
                anti_aliasing: AntiAliasing::Standard,
                anisotropy: Anisotropy::X8,
                enhanced_focus: false,
                smooth_gradients: true,
            },
            Self::High => Filters {
                anti_aliasing: AntiAliasing::High,
                anisotropy: Anisotropy::X16,
                enhanced_focus: true,
                smooth_gradients: true,
            },
            Self::Custom(filters) => filters,
        }
    }

    pub(super) fn edit(&mut self, change: impl FnOnce(&mut Filters)) {
        let mut filters = self.filters();
        change(&mut filters);
        *self = [Self::Classic, Self::Balanced, Self::High]
            .into_iter()
            .find(|preset| preset.filters() == filters)
            .unwrap_or(Self::Custom(filters));
    }

    pub(super) fn cycle(self, forward: bool) -> Self {
        match (self, forward) {
            (Self::Classic, true) | (Self::High, false) => Self::Balanced,
            (Self::Balanced, true) | (Self::Classic | Self::Custom(_), false) => Self::High,
            (Self::High | Self::Custom(_), true) | (Self::Balanced, false) => Self::Classic,
        }
    }
}

#[test]
fn vulkan_migrates_legacy_presets_and_reloads_each_saved_filter() {
    assert_eq!(SceneQuality::High.for_vulkan(16), SceneQuality::Classic);
    for level in [
        Anisotropy::Native,
        Anisotropy::X4,
        Anisotropy::X8,
        Anisotropy::X16,
    ] {
        let mut saved = SceneQuality::Classic;
        saved.edit(|filters| filters.anisotropy = level);
        assert_eq!(saved.for_vulkan(16), saved);
        assert_eq!(saved.for_vulkan(0).filters().anisotropy, Anisotropy::Native);
        assert_eq!(
            saved.for_vulkan(8).filters().anisotropy,
            level.limited_to(8)
        );
    }
}
