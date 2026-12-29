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
            if (family, group, blend, mask, units) == ("particles", 1, 0, 0x309, DIFFUSE) {
                return &[AdditiveMaskRgb];
            }
            if family != "standard" {
                return &[];
            }
            return match (group, blend, features, mask, units) {
                (0, 0, 0x1014, 0x187, DIFFUSE) => &[CutoutRgb],
                (1, 0, 0x110, 0x109, DIFFUSE) => &[SoftCutoutRgb, OverlayMaskRgb],
                (0x20, 0, 0x110, 0x10d, DIFFUSE) => &[CulledCutoutRgb],
                (0, 0, 0x10, 0x105, DIFFUSE) => {
                    &[OverlayCutoutRgb, CulledCutoutRgb, CutoutMask, SoftCutoutRgb]
                }
                (0, 0, 0x14, 0x105, DIFFUSE) | (0x20, 0, 0x10, 0x105, DIFFUSE) => {
                    &[CulledCutoutRgb, SoftCutoutRgb]
                }
                (1, 0, 0x10, 0x101, DIFFUSE) => &[OverlayCutout, SoftCutoutRgb],
                (0x21, 0, 0x110, 0x109, DIFFUSE) | (0x21, 0, 0x10, 0x101, DIFFUSE) => {
                    &[SoftCutoutRgb]
                }
                (1, ALPHA, 0x10, 0x101, DIFFUSE) => &[OverlayCutoutRgb],
                (0, 0, 1, 0x10d, 0) => &[OverlayCutout],
                (0 | 1, 2, 0x10, 0x101, DIFFUSE) => &[CutoutMask],
                _ => &[],
            };
        }
        match (family, group, blend, mask, units) {
            ("fur", 2, 0, 0x187, DIFFUSE | 0x1001) => &[Translucent, ReplaceRgb],
            ("multimesh", 0, 0, 0x18d, SPRITE) => &[Opaque],
            ("standard", 0, 0x10, 0x410d, 0x483) if features == 0x135 => &[SoftOverlayRgb],
            ("standard", 0, 0, 0x410d, 0xf) if features == 0xb7 => &[Opaque],
            ("standard", 2, 0x10, 0x187, DIFFUSE) if features == 0x1014 => &[TwoSidedTranslucent],
            ("standard", 2, 0, 0x105, DIFFUSE) if features == 0x10 => &[Overlay],
            ("standard", 2, 0x20, 0x4187, 0x6c3) => &[TwoSidedTranslucent],
            ("downsample", 0, 0, 0x101, DIFFUSE) => &[Composite],
            ("unwrapuv", 1, 0, 0x109, DIFFUSE) => &[Overlay],
            ("particles", 1, 0, 0x309, DIFFUSE) => &[
                SoftLight,
                AdditiveOverlay,
                GlowOverlay,
                SoftOverlayRgb,
                Overlay,
                LightSprite,
            ],
            ("multimesh", 1, 0, 0x181, DIFFUSE) => &[SoftLight, SoftOverlay],
            ("standard", 0, 0, 0x105, 0) if features == 0 => &[Composite, AdditiveOverlay],
            ("standard", 0, 0, 0x187, 0) if features == 0x1000 => &[Composite, TwoSidedOverlay],
            ("standard", 0, 0, 0x10d, 0) if features == 1 => &[Composite],
            ("standard", 0, 0, 0x105, 0x10 | 0x11) if matches!(features, 8 | 0x1c) => {
                &[Translucent]
            }
            ("standard", 0, 0, 0x10d, DIFFUSE) if features == 0x114 => &[SoftOverlayRgb],
            ("standard", 0, 0, 0x105, DIFFUSE) if features == 0x10 => {
                &[Translucent, AdditiveParticle]
            }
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
                AdditiveOverlay,
            ],
            ("standard", 1, 0, 0x183, DIFFUSE) => &[MeshLight],
            ("standard", 2, 0, 0x10d, 0) if features == 5 => &[Translucent],
            ("standard", 1, 0, 0x109, 0) => &[AlphaMask, Overlay, MultiMesh],
            ("standard", 1, 0, 0x101, SPRITE) => &[Opaque],
            ("standard", 1, 0, 0x109, DIFFUSE) => &[SoftOverlayRgb],
            ("standard", 0x21, 0, 0x101, DIFFUSE) => &[SoftOverlayRgb],
            ("standard", 0 | 0x20, 0, 0x10d, DIFFUSE | 0x11)
                if matches!(features, 0x110 | 0x1d) =>
            {
                &[SoftOverlayRgb]
            }
            ("standard", 0 | 0x22, 0, 0x187, 0) if features == 0x1005 => &[Translucent],
            ("standard", 2, 0, 0x187, 0) if features == 0x1005 => &[SoftOverlayRgb],
            ("standard", 2 | 0x22, 0 | 0x81, 0x4187, 2 | 7 | 0x4007) => &[Translucent],
            ("standard", 0, 0 | 0x10, 0x410d, 0x17 | 0x497) => &[Translucent],
            ("standard", 2 | 0x22, 0, 0x105, DIFFUSE) if features == 0x14 => &[MeshLight],
            ("standard", 2, 0, 0x105, 0x11) if features == 0x1c => &[Translucent],
            ("standard", 0, 0, 0x105, DIFFUSE) if features == 0x14 => {
                &[Translucent, SoftOverlayRgb]
            }
            ("standard", 1, 0, 0x101, 0) => &[Opaque, TranslucentRgba, SoftOverlayRgb],
            ("standard", 2, 0 | 0x10, 0x005, DIFFUSE)
            | ("standard", 0x22, 0, 0x00d | 0x087, DIFFUSE) => &[Emissive],
            ("standard", 2, 0, 0x105, 0) if features == 4 => &[Translucent],
            ("standard", 0x20, 0, 0x105, DIFFUSE) if features == 0x14 => {
                &[MeshLight, TwoSidedTranslucent, SoftOverlayRgb]
            }
            ("standard", 0x20, 0, 0x105, DIFFUSE) if features == 0x10 => {
                &[SurfaceOverlay, SoftOverlayRgb]
            }
            ("standard", 0x21, 0, 0x109, DIFFUSE) => &[SoftOverlayRgb, Translucent],
            ("standard", 0x41, 0, 0x101, 0) => {
                &[DepthMask, DepthModulate, SoftOpaque, Opaque, Composite]
            }
            ("standard", 0x41 | 0x61, 0, 0x101, DIFFUSE) => {
                &[DepthModulate, SoftGlow, SurfaceModulate, Opaque, SoftOpaque]
            }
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
