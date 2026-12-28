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
