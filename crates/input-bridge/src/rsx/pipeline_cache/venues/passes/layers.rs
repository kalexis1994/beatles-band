//! Unlit layers and intermediate passes can share vertex layouts with solid
//! geometry. Distinguish their blend families before generating any variants.
use super::{DIFFUSE, Pass, sampled_units};

const SPRITE: u16 = DIFFUSE | (1 << 3);
const ALPHA: u64 = 0x04;
const ADDITIVE: u64 = 0x08;

impl Pass {
    /// Classify unlit passes for the guest color attachment. These are also
    /// used for intermediate surfaces when the final display is HDR.
    pub(in crate::rsx::pipeline_cache::venues) fn color_layers(
        family: &str,
        variation: u64,
        mask: u32,
        pixel: &str,
    ) -> &'static [Self] {
        use Pass::*;
        let group = (variation >> 16) & 0xff;
        let blend = (variation >> 24) & 0xff;
        let features = variation & 0xffff;
        let units = sampled_units(pixel);
        if pixel.contains("discard;") {
            if !pixel.contains(".a > _rsx_alpha_ref") {
                return &[];
            }
            if (family, group, blend, mask, units) == ("fur", 2, 0, 0x187, 0x1001) {
                return &[CulledCutoutRgb, CutoutReplaceRgb];
            }
            if family != "standard" {
                return &[];
            }
            return match (group, blend, features, mask, units) {
                (0, 0, 0x10, 0x105, DIFFUSE) => &[OverlayCutoutRgb, CulledCutoutRgb, CutoutMask],
                (0, 0, 0x14, 0x105, DIFFUSE) => &[CulledCutoutRgb],
                (1, ALPHA, 0x10, 0x101, DIFFUSE) => &[OverlayCutoutRgb],
                (1, 0, 0x10, 0x101, DIFFUSE) | (0, 0, 1, 0x10d, 0) => &[OverlayCutout],
                (0 | 1, 2, 0x10, 0x101, DIFFUSE) => &[CutoutMask],
                _ => &[],
            };
        }
        match (family, group, blend, mask, units) {
            ("fur", 2, 0, 0x187, DIFFUSE | 0x1001) => &[Translucent, ReplaceRgb],
            ("downsample", 0, 0, 0x101, DIFFUSE) => &[Composite],
            ("unwrapuv", 1, 0, 0x109, DIFFUSE) => &[Overlay],
            ("particles", 1, 0, 0x309, DIFFUSE) => {
                &[SoftLight, AdditiveOverlay, GlowOverlay, SoftOverlayRgb]
            }
            ("multimesh", 1, 0, 0x181, DIFFUSE) => &[SoftLight, SoftOverlay],
            ("standard", 0, 0, 0x105, 0) if features == 0 => &[Composite, AdditiveOverlay],
            ("standard", 0, 0, 0x187, 0) if features == 0x1000 => &[Composite, TwoSidedOverlay],
            ("standard", 0, 0, 0x10d, 0) if features == 1 => &[Composite],
            ("standard", 0, 0, 0x105, 0x10 | 0x11) if matches!(features, 8 | 0x1c) => {
                &[Translucent]
            }
            ("standard", 0, 0, 0x10d, DIFFUSE) if features == 0x114 => &[SoftOverlayRgb],
            ("standard", 0, 0, 0x105, DIFFUSE) if features == 0x10 => &[Translucent],
            ("standard", 0, 0, 0x410d, 7) if features == 0x37 => {
                &[Translucent, TwoSidedTranslucent]
            }
            ("standard", 0x20, 0, 0x105, 0x11) if features == 0x1c => &[SoftOverlayRgb],
            ("standard", 0x22, 0, 0x187, 0) if features == 0x1001 => &[Translucent],
            ("standard", 0, 0, 0x10d, DIFFUSE) if features == 0x11 => &[Overlay],
            ("standard", 1, 0, 0x101, DIFFUSE) if features == 0x10 => &[
                Overlay,
                AdditiveParticle,
                SoftLight,
                SoftGlow,
                TranslucentRgba,
                AdditiveOverlayRgb,
            ],
            ("standard", 1, 0, 0x183, DIFFUSE) => &[MeshLight],
            ("standard", 1, 0, 0x109, 0) => &[AlphaMask],
            ("standard", 1, 0, 0x101, 0) => &[Opaque, TranslucentRgba],
            ("standard", 2, 0 | 0x10, 0x005, DIFFUSE)
            | ("standard", 0x22, 0, 0x00d | 0x087, DIFFUSE) => &[Emissive],
            ("standard", 2, 0, 0x105, 0) if features == 4 => &[Translucent],
            ("standard", 0x20, 0, 0x105, DIFFUSE) if features == 0x14 => {
                &[MeshLight, TwoSidedTranslucent]
            }
            ("standard", 0x20, 0, 0x105, DIFFUSE) if features == 0x10 => &[SurfaceOverlay],
            ("standard", 0x21, 0, 0x109, DIFFUSE) => &[SoftOverlayRgb],
            ("standard", 0x41, 0, 0x101, 0) => &[DepthMask, DepthModulate],
            ("standard", 0x41 | 0x61, 0, 0x101, DIFFUSE) => &[DepthModulate, SoftGlow],
            _ => &[],
        }
    }

    /// The live renderer preserves the light behind translucent pixels by
    /// exporting their alpha to a second attachment.
    pub(in crate::rsx::pipeline_cache::venues) fn lighting_layers(
        family: &str,
        variation: u64,
        mask: u32,
        pixel: &str,
    ) -> &'static [Self] {
        use Pass::*;
        let group = (variation >> 16) & 0xff;
        let blend = (variation >> 24) & 0xff;
        let units = sampled_units(pixel);
        if pixel.contains("discard;") {
            return match (family, group, blend, mask, units) {
                ("standard", 1, ALPHA, 0x101, DIFFUSE) if pixel.contains(".a > _rsx_alpha_ref") => {
                    &[OverlayCutoutRgb]
                }
                _ => &[],
            };
        }
        match (family, group, blend, mask, units) {
            ("standard", 1, 0 | ALPHA, 0x101, DIFFUSE) => &[MultiMesh, SoftOverlayRgb],
            ("standard", 1, ADDITIVE, 0x101, DIFFUSE) => &[AdditiveOverlayRgb, AdditiveParticle],
            ("standard", 1, ADDITIVE, 0x101, 0) => &[TwoSidedAdditiveRgb],
            ("standard", 0, ALPHA, 0x105, DIFFUSE | SPRITE) => &[MultiMesh],
            ("standard", 0, ADDITIVE, 0x10d, DIFFUSE) => &[TwoSidedAdditiveRgb, LightSprite],
            ("multimesh", 1, ADDITIVE, 0x181, DIFFUSE) => &[AdditiveOverlayRgb],
            ("multimesh", 1, ALPHA, 0x181, DIFFUSE) | ("multimesh", 0, ALPHA, 0x185, SPRITE) => {
                &[MultiMesh]
            }
            ("multimesh", 0, ADDITIVE, 0x18d, DIFFUSE) => &[MeshLight],
            ("particles", 1, ADDITIVE, 0x309, DIFFUSE) => &[AdditiveOverlay, AdditiveOverlayRgb],
            _ => &[],
        }
    }
}
