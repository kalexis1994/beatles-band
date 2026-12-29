//! Color layers and intermediate passes can share vertex layouts with solid
//! geometry. Distinguish their blend families before generating any variants.
use super::{ALPHA, DIFFUSE, LIGHTING, Pass, SHADOWED_DIFFUSE, cutouts, sampled_units};

const SPRITE: u16 = DIFFUSE | (1 << 3);
const ADDITIVE: u64 = 0x08;

impl Pass {
    /// Classify passes for the guest color attachment. These are also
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
            return cutouts::layers(family, group, blend, features, mask, units);
        }
        match (family, group, blend, mask, units) {
            ("fur", 2, 0, 0x187, DIFFUSE | 0x1001) => &[Translucent, ReplaceRgb],
            ("fur", 2, 0x10, 0x187, 0x1001) if features == 0x1010 => &[Translucent, ReplaceRgb],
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
            ("standard", 0, 0, 0x10d, DIFFUSE) if features == 0x11 => &[Overlay, SoftOverlayRgb],
            // One position/UV program serves plain overlays, stencil masks
            // and lighting sprites. Each state is a separate live cache key.
            ("standard", 1, 0, 0x101, DIFFUSE) if features == 0x10 => &[
                Overlay,
                AdditiveParticle,
                SoftLight,
                SoftGlow,
                TranslucentRgba,
                AdditiveOverlayRgb,
                AdditiveOverlay,
                SoftOpaque,
                Opaque,
                OverlayModulate,
                TwoSidedSoftLight,
                TwoSidedSoftOverlay,
                LightSprite,
                TwoSidedSoftOverlayRgb,
                StencilTestSoftOverlay,
                StencilWriteSoftOverlay,
                StencilWriteTranslucent,
            ],
            ("standard", 1, 0, 0x183, DIFFUSE) => &[MeshLight],
            ("standard", 2, 0, 0x10d, 0) if features == 5 => &[Translucent, SoftOverlayRgb],
            ("standard", 1, 0, 0x109, 0) => &[
                AlphaMask,
                Overlay,
                MultiMesh,
                SoftOverlayRgb,
                StencilTestAdditive,
            ],
            ("standard", 1, 0, 0x101, SPRITE) => &[Opaque],
            ("standard", 1, 0, 0x109, DIFFUSE) => &[SoftOverlayRgb],
            ("standard", 0x21, 0, 0x101, DIFFUSE) => {
                &[SoftOverlayRgb, AdditiveParticle, TwoSidedTranslucent]
            }
            ("standard", 0x20, 0, 0x10d, DIFFUSE) if features == 0x110 => {
                &[SoftOverlayRgb, StencilWriteTranslucent]
            }
            ("standard", 0 | 0x20, 0, 0x10d, DIFFUSE | 0x11)
                if matches!(features, 0x110 | 0x1d) =>
            {
                &[SoftOverlayRgb]
            }
            ("standard", 0 | 0x22, 0, 0x187, 0) if features == 0x1005 => &[Translucent],
            ("standard", 2, 0, 0x187, 0) if features == 0x1005 => &[SoftOverlayRgb],
            ("standard", 2, 0, 0x4187, 2) => &[Translucent, SoftOverlayRgb],
            ("standard", 2 | 0x22, 0 | 0x81, 0x4187, 2 | 7 | 0x4007) => &[Translucent],
            ("standard", 0, 0 | 0x10, 0x410d, 0x17 | 0x497) => &[Translucent],
            ("standard", 2 | 0x22, 0, 0x105, DIFFUSE) if features == 0x14 => &[MeshLight],
            ("standard", 2, 0, 0x105, 0x11) if features == 0x1c => &[Translucent],
            ("standard", 0, 0, 0x105, DIFFUSE) if features == 0x14 => {
                &[Translucent, SoftOverlayRgb, TwoSidedSoftOverlayRgb]
            }
            ("standard", 1, 0, 0x101, 0) => &[Opaque, TranslucentRgba, SoftOverlayRgb, LightSprite],
            ("standard", 2, 0 | 0x10, 0x005, DIFFUSE)
            | ("standard", 0x22, 0, 0x00d | 0x087, DIFFUSE) => &[Emissive],
            ("standard", 2, 0, 0x105, 0) if features == 4 => &[Translucent],
            ("standard", 0x20, 0, 0x105, DIFFUSE) if features == 0x14 => {
                &[MeshLight, TwoSidedTranslucent, SoftOverlayRgb, LightSprite]
            }
            ("standard", 0x20, 0, 0x105, DIFFUSE) if features == 0x10 => &[
                SurfaceOverlay,
                SoftOverlayRgb,
                TwoSidedSoftOverlayRgb,
                StencilWriteTranslucent,
            ],
            ("standard", 0x21, 0, 0x109, DIFFUSE) => &[SoftOverlayRgb, Translucent],
            ("standard", 0x41, 0, 0x101, 0) => &[
                DepthMask,
                DepthModulate,
                SoftOpaque,
                Opaque,
                Composite,
                StencilWriteOpaque,
            ],
            ("standard", 0x41, 0, 0x101, DIFFUSE) => &[
                DepthModulate,
                SoftGlow,
                SurfaceModulate,
                Opaque,
                SoftOpaque,
                TwoSidedModulate,
                ReverseSubtract,
                TwoSidedReverseSubtract,
            ],
            ("standard", 0x61, 0, 0x101, DIFFUSE) => {
                &[DepthModulate, SoftGlow, SurfaceModulate, Opaque, SoftOpaque]
            }
            ("standard", 0, 0, 0x105, 0) if features == 4 => &[MultiMesh, SoftOverlayRgb],
            ("standard", 0, 0, 0x10d, 0) if features == 0x104 => &[SoftOverlayRgb],
            ("standard", 1, 0, 0x183, 0) if features == 0x1000 => &[Composite],
            ("standard", 2, 0, 0x105, 0) if features == 0 => &[AdditiveParticle],
            ("standard", 0x20, 0, 0x105, 0x10)
                if features == 0xc && pixel.contains("rsx_tex4.Sample(") =>
            {
                &[Translucent]
            }
            ("standard", 0x40, 0, 0x105 | 0x10d, DIFFUSE) if matches!(features, 0x14 | 0x114) => {
                &[StencilWriteOpaque]
            }
            ("standard", 0x41, 0, 0x109, 0) => &[StencilTestModulate],
            ("standard", 0x41, 0, 0x109, DIFFUSE) => &[TwoSidedModulate],
            ("standard", 0x60, 0, 0x105 | 0x10d, DIFFUSE) if matches!(features, 0x10 | 0x110) => {
                &[SoftOpaque]
            }
            ("standard", 0 | 1, ALPHA, 0x105 | 0x101, DIFFUSE) if features == 0x10 => {
                &[TwoSidedSoftOverlayRgb]
            }
            ("standard", 0x20, ALPHA, 0x105, DIFFUSE) if matches!(features, 0x10 | 0x14) => {
                &[SoftOverlayRgb]
            }
            ("standard", 0, ADDITIVE, 0x105, DIFFUSE) if features == 0x10 => &[LightSprite],
            ("standard", 0, 0x20, 0x10d, SHADOWED_DIFFUSE) if features == 0x15 => {
                &[StencilWriteTranslucent]
            }
            ("standard", 0x40, 0x20, 0x10d, SHADOWED_DIFFUSE)
                if matches!(features, 0x11 | 0x115) =>
            {
                &[StencilWriteOpaque]
            }
            ("standard", 2, 0, 0x10d, DIFFUSE) if features == 0x11 => {
                &[SoftOverlayRgb, AdditiveParticle]
            }
            ("standard", 2 | 0x22, 0, 0x410d, 3) if features == 0x35 => &[Translucent],
            ("standard", 0x12 | 0x32, 0, 0x4187, 3) if features == 0x5035 => &[Translucent],
            ("standard", 0x20, 0, 0x410d, 3) if matches!(features, 0x35 | 0x4031) => {
                &[SoftOverlayRgb]
            }
            ("standard", 0, 0x10, 0x10d, LIGHTING) if features == 5 => &[SoftOverlayRgb],
            ("standard", 2, 0x40, 0x187, DIFFUSE) if features == 0x5015 => &[Translucent],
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
