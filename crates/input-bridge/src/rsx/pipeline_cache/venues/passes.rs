//! Startup predictions for the BLES00532 material families. A pass describes
//! immutable PSO state only. The alpha reference comes from each live draw.
mod disc;
mod layers;
use super::super::PipelineState;
use serde::{Deserialize, Serialize};

const DIFFUSE: u16 = 1;
const LIGHTING: u16 = (1 << 7) | (1 << 10);
const LIT_DIFFUSE: u16 = LIGHTING | DIFFUSE;
const LIT_DETAIL: u16 = LIT_DIFFUSE | (1 << 1);
const LIT_DETAIL_NORMAL: u16 = LIT_DETAIL | (1 << 2);
const SHADOWS: u16 = (1 << 6) | (1 << 9);
const SHADOWED_DIFFUSE: u16 = LIT_DIFFUSE | SHADOWS;
const SHADOWED_DETAIL_NORMAL: u16 = LIT_DETAIL_NORMAL | SHADOWS;
const ENVIRONMENT: u16 = LIT_DETAIL | (1 << 2) | (1 << 4) | (1 << 6) | (1 << 9);
const SCENE: u16 = (1 << 6) | (1 << 8) | (1 << 9) | (1 << 13);
const GREATER: u32 = 0x204;

/// Both the sampler array and the separate texture declarations for cube
/// maps have an explicit unit number. Ignore declarations and constants.
pub(in crate::rsx::pipeline_cache) fn sampled_units(pixel: &str) -> u16 {
    let mut mask = 0;
    for access in pixel.split("rsx_tex").skip(1) {
        let Some((name, _)) = access.split_once(".Sample(") else {
            continue;
        };
        let number = name
            .strip_prefix('[')
            .and_then(|s| s.strip_suffix(']'))
            .unwrap_or(name);
        if let Ok(unit) = number.parse::<u32>()
            && unit < 16
        {
            mask |= 1 << unit;
        }
    }
    mask
}

pub(in crate::rsx::pipeline_cache) fn needs_lit_cutout(pixel: &str) -> bool {
    matches!(
        sampled_units(pixel),
        LIT_DIFFUSE
            | LIT_DETAIL_NORMAL
            | SHADOWED_DETAIL_NORMAL
            | disc::LIT_NORMAL
            | disc::SHADOWED_NORMAL
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub(super) enum Pass {
    Opaque,
    TwoSidedOpaque,
    OpaqueAlways,
    Translucent,
    TwoSidedTranslucent,
    Cutout,
    CutoutRgb,
    CulledCutoutRgb,
    AlphaOverlay,
    SoftOverlay,
    SoftOverlayRgb,
    AdditiveParticle,
    Modulate,
    Glow,
    Emissive,
    LightSprite,
    BackgroundLight,
    MultiMesh,
    Composite,
    Overlay,
    OverlayCutout,
    OverlayCutoutRgb,
    AdditiveOverlay,
    AdditiveOverlayRgb,
    TwoSidedAdditiveRgb,
    SoftLight,
    MeshLight,
    GlowOverlay,
    FrontCulledVolume,
    TwoSidedVolume,
    SoftGlow,
    SoftCutoutRgb,
    OverlayMaskRgb,
    AdditiveMaskRgb,
    SoftOpaque,
    SurfaceModulate,
    DepthMask,
    DepthModulate,
    AlphaMask,
    CutoutMask,
    ReplaceRgb,
    CutoutReplaceRgb,
    TwoSidedOverlay,
    TranslucentRgba,
    SurfaceOverlay,
}

impl Pass {
    pub(super) fn writes_motion(self) -> bool {
        matches!(self, Self::Opaque | Self::TwoSidedOpaque)
    }

    pub(super) fn matching(
        family: &str,
        variation: u64,
        attributes: u32,
        pixel: &str,
    ) -> &'static [Self] {
        use Pass::*;
        if pixel.contains("rsx_tex[4].Sample") {
            return &[];
        }
        let units = sampled_units(pixel);
        if pixel.contains("discard;") {
            if !pixel.contains(".a > _rsx_alpha_ref") {
                return &[];
            }
            return match (family, attributes, units) {
                ("standard", 0x101, DIFFUSE) => &[Cutout, CutoutRgb],
                ("standard", 0x10d, LIT_DIFFUSE) => &[Cutout],
                _ => &[],
            };
        }
        // Venue geometry can share its program pair with a transparent pass.
        // These groups also include unlit props and skinned performers.
        let group = (variation >> 16) & 0xff;
        if family == "standard"
            && matches!(group, 0x60..=0x62)
            && matches!(attributes, 0x105 | 0x109 | 0x10d | 0x187 | 0x410d)
            && matches!(units & LIGHTING, 0 | LIGHTING)
        {
            return if attributes == 0x410d && units == ENVIRONMENT {
                &[Opaque, Translucent]
            } else {
                &[Opaque]
            };
        }
        if family == "standard"
            && super::stage_variant(variation)
            && attributes & 0x105 == 0x105
            && units & LIGHTING == LIGHTING
        {
            return &[Opaque];
        }
        match (family, attributes, units) {
            ("postprocess", 0x101, SCENE) => &[Composite],
            ("multimesh", 0x185, 0) if group == 0x20 => &[Opaque],
            ("multimesh", 0x181, DIFFUSE) => &[MultiMesh],
            ("standard", 0x101, DIFFUSE) => &[AlphaOverlay, SoftOverlay, Glow],
            // Single-map overlays use the plain UV variant. Other mesh
            // features sharing this layout would crowd out unrelated passes.
            ("standard", 0x105, DIFFUSE) if variation & 0xffff == 0x10 => {
                &[AlphaOverlay, OpaqueAlways]
            }
            ("standard", 0x101, 0x09) => &[LightSprite],
            ("standard", 0x187, 0) if group == 0x00 => &[BackgroundLight],
            ("standard", 0x00d | 0x087, LIT_DIFFUSE) if group == 0x22 => &[Emissive],
            ("standard", 0x4187, 0x03 | LIT_DETAIL) if matches!(group, 0x02 | 0x22) => {
                &[Translucent, TwoSidedTranslucent]
            }
            ("standard", 0x410d, ENVIRONMENT) => &[Translucent],
            _ => &[],
        }
    }

    pub(super) fn state(self, attribute_mask: u32) -> PipelineState {
        use Pass::*;
        const ONE: u32 = 1;
        const SRC_ALPHA: u32 = 0x302;
        const INV_SRC_ALPHA: u32 = 0x303;
        const ADD: u32 = 0x8006;
        const MAX: u32 = 0x8008;
        const LESS: u32 = 0x201;
        const LEQUAL: u32 = 0x203;
        const ALWAYS: u32 = 0x207;
        let mut words = [0; 32];
        if matches!(
            self,
            Cutout
                | CutoutRgb
                | CulledCutoutRgb
                | OverlayCutout
                | OverlayCutoutRgb
                | CutoutMask
                | CutoutReplaceRgb
                | SoftCutoutRgb
                | OverlayMaskRgb
                | AdditiveMaskRgb
        ) {
            words[0..2].copy_from_slice(&[1, GREATER]);
        }
        let factors = match self {
            Opaque | TwoSidedOpaque | OpaqueAlways | Composite | CutoutMask | AlphaMask
            | SoftOpaque => None,
            DepthMask => Some((0, ONE)),
            ReplaceRgb | CutoutReplaceRgb => Some((ONE, 0)),
            Modulate | DepthModulate | SurfaceModulate => Some((0, 0x300)), // ZERO, SRC_COLOR
            Glow | GlowOverlay | FrontCulledVolume | TwoSidedVolume | SoftGlow => Some((ONE, ONE)),
            AdditiveMaskRgb | Emissive | LightSprite | BackgroundLight | AdditiveParticle
            | AdditiveOverlay | AdditiveOverlayRgb | TwoSidedAdditiveRgb | SoftLight
            | MeshLight => Some((SRC_ALPHA, ONE)),
            OverlayMaskRgb | SoftCutoutRgb | TwoSidedOverlay | TranslucentRgba | Overlay
            | OverlayCutout | OverlayCutoutRgb | SurfaceOverlay | AlphaOverlay | SoftOverlay
            | SoftOverlayRgb | Cutout | CutoutRgb | Translucent | TwoSidedTranslucent
            | MultiMesh | CulledCutoutRgb => Some((SRC_ALPHA, INV_SRC_ALPHA)),
        };
        if let Some((source, destination)) = factors {
            words[4..11].copy_from_slice(&[1, source, destination, ONE, ONE, ADD, MAX]);
        }
        let depth = match self {
            Composite | MultiMesh | BackgroundLight | TwoSidedOverlay | Overlay | OverlayCutout
            | OverlayCutoutRgb | AdditiveOverlay | AdditiveOverlayRgb | TwoSidedAdditiveRgb
            | GlowOverlay | FrontCulledVolume | TwoSidedVolume => [0, 0, 0],
            SoftOverlay | SoftOverlayRgb | LightSprite | AdditiveParticle | Modulate
            | SoftLight | SoftGlow | SoftCutoutRgb | SoftOpaque => [1, 0, LEQUAL],
            OverlayMaskRgb | AdditiveMaskRgb | OpaqueAlways | AlphaOverlay => [1, 1, ALWAYS],
            Emissive | DepthModulate | SurfaceOverlay => [1, 1, LEQUAL],
            AlphaMask => [1, 0, LESS],
            Opaque | TwoSidedOpaque | Translucent | TwoSidedTranslucent | Cutout | CutoutRgb
            | CulledCutoutRgb | Glow | MeshLight | DepthMask | CutoutMask | ReplaceRgb
            | CutoutReplaceRgb | TranslucentRgba | SurfaceModulate => [1, 1, LESS],
        };
        words[11..14].copy_from_slice(&depth);
        if !matches!(
            self,
            TwoSidedOverlay
                | TwoSidedVolume
                | TwoSidedAdditiveRgb
                | TwoSidedOpaque
                | TwoSidedTranslucent
                | Cutout
                | CutoutRgb
                | LightSprite
        ) {
            let face = if self == FrontCulledVolume {
                0x404
            } else {
                0x405
            };
            words[14..16].copy_from_slice(&[1, face]);
        }
        words[16] = 0x901; // Counterclockwise
        words[17] = match self {
            AlphaMask => 0x01000000,
            OverlayMaskRgb | AdditiveMaskRgb | SoftCutoutRgb | ReplaceRgb | CutoutReplaceRgb
            | OverlayCutoutRgb | AdditiveOverlayRgb | TwoSidedAdditiveRgb | MeshLight
            | CutoutMask | SurfaceOverlay | SoftOverlayRgb | AdditiveParticle | Translucent
            | TwoSidedTranslucent | Emissive | LightSprite | MultiMesh | CutoutRgb
            | CulledCutoutRgb => 0x00010101,
            _ => 0x01010101,
        };
        words[19] = 1; // One non-FP16 render target
        PipelineState {
            words,
            attribute_mask,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rsx::pipeline_cache::render_state;

    fn samples(units: &[u8]) -> String {
        units
            .iter()
            .map(|unit| format!("rsx_tex[{unit}].Sample(uv);"))
            .collect()
    }

    #[test]
    fn extended_lit_geometry_and_translucent_sprites_keep_separate_depth_states() {
        let lit = samples(&[0, 1, 2, 7, 10, 14]);
        assert_eq!(
            Pass::disc("standard", 0x0020_1140_0037, 0x410d, &lit),
            [Pass::Opaque]
        );
        let sprite = Pass::color_layers("standard", 0x0021_0110, 0x109, &samples(&[0]));
        assert_eq!(sprite, [Pass::SoftOverlayRgb, Pass::Translucent]);
        assert_eq!(sprite[0].state(0x109).words[12], 0);
        assert_eq!(sprite[1].state(0x109).words[12], 1);
    }

    #[test]
    fn disc_particles_and_transparent_meshes_keep_distinct_depth_and_alpha() {
        let diffuse = samples(&[0]);
        let particles = Pass::disc("particles", 0x10000, 0x309, &diffuse);
        assert_eq!(particles, [Pass::SoftOverlay, Pass::AdditiveParticle]);
        let additive = particles[1].state(0x309);
        assert_eq!(additive.words[5..7], [0x302, 1]);
        assert_eq!(additive.words[11..14], [1, 0, 0x203]);
        assert_eq!(additive.words[17], 0x00010101);
        let lit = samples(&[0, 1, 2, 6, 7, 9, 10]);
        assert!(needs_lit_cutout(&lit));
        assert_eq!(
            Pass::disc("standard", 0x200000, 0x410d, &lit),
            [Pass::Translucent]
        );
        let cutout = format!("{lit}if (!(color.a > _rsx_alpha_ref)) discard;");
        let passes = Pass::disc("standard", 0x200000, 0x410d, &cutout);
        assert_eq!(passes, [Pass::CulledCutoutRgb]);
        let state = passes[0].state(0x410d);
        assert_eq!(state.words[0..2], [1, GREATER]);
        assert_eq!(state.words[11..16], [1, 1, 0x201, 1, 0x405]);
        assert_eq!(state.words[17], 0x00010101);
        assert!(Pass::disc("standard", 0x200000, 0x410d, &cutout.replace('>', "<")).is_empty());
        assert!(Pass::disc("particles", 0x10000, 0x101, &diffuse).is_empty());
        assert_eq!(
            Pass::disc("blur", 0x10000, 0x101, &diffuse),
            [Pass::Composite]
        );
    }

    #[test]
    fn detailed_cutouts_do_not_promote_unverified_pipeline_layouts() {
        let pixel = samples(&[0, 1, 2, 7, 10]);
        assert!(needs_lit_cutout(&pixel));
        assert!(!needs_lit_cutout(&samples(&[0, 1, 2, 7])));
        assert!(!needs_lit_cutout(&samples(&[0, 1, 2, 4, 7, 10])));
        let tested = format!("{pixel}if (!(color.a > _rsx_alpha_ref)) discard;");
        assert!(Pass::matching("standard", 0, 0x10d, &tested).is_empty());
    }

    #[test]
    fn cutouts_require_the_buffered_comparison_and_matching_layout() {
        let mut pixel = samples(&[0, 7, 10]);
        assert!(needs_lit_cutout(&pixel));
        assert!(Pass::matching("standard", 0, 0x10d, &pixel).is_empty());
        pixel.push_str("if (!(color.a > _rsx_alpha_ref)) discard;");
        assert_eq!(Pass::matching("standard", 0, 0x10d, &pixel), [Pass::Cutout]);
        assert!(Pass::matching("standard", 0, 0x101, &pixel).is_empty());
        assert!(Pass::matching("standard", 0, 0x10d, &pixel.replace('>', "<")).is_empty());
        let state = Pass::Cutout.state(0x10d);
        assert_eq!(&state.words[..4], &[1, 516, 0, 0]);
        assert_eq!(&state.words[11..16], &[1, 1, 513, 0, 0]);
    }

    #[test]
    fn unlit_cutouts_may_preserve_destination_alpha() {
        let pixel = "rsx_tex[0].Sample(uv); if (!(color.a > _rsx_alpha_ref)) discard;";
        let passes = Pass::matching("standard", 0, 0x101, pixel);
        assert_eq!(passes, [Pass::Cutout, Pass::CutoutRgb]);
        let mut rgba = passes[0].state(0x101);
        assert_eq!(rgba.words[17], 0x01010101);
        rgba.words[17] = 0x00010101;
        assert_eq!(rgba, passes[1].state(0x101));
    }

    #[test]
    fn translucent_surfaces_keep_culling_variants_and_preserve_destination_alpha() {
        let pixel = samples(&[1, 0, 7, 10, 0]);
        let passes = Pass::matching("standard", 0x22_0000, 0x4187, &pixel);
        assert_eq!(passes, [Pass::Translucent, Pass::TwoSidedTranslucent]);
        assert!(Pass::matching("standard", 0, 0x4187, &pixel).is_empty());
        let mut front = passes[0].state(0x4187).words;
        let both = passes[1].state(0x4187).words;
        assert_eq!(&front[4..11], &[1, 770, 771, 1, 1, 32774, 32776]);
        assert_eq!(&front[14..20], &[1, 1029, 2305, 65793, 0, 1]);
        front[14] = 0;
        render_state::normalize(&mut front);
        assert_eq!(front, both);
    }

    #[test]
    fn additive_lights_and_composites_do_not_inherit_depth_or_blend_state() {
        let sprite = Pass::LightSprite.state(0x101);
        assert_eq!(&sprite.words[5..7], &[770, 1]);
        assert_eq!(&sprite.words[11..16], &[1, 0, 515, 0, 0]);
        let scene = samples(&[6, 8, 9, 13]);
        assert_eq!(
            Pass::matching("postprocess", 0, 0x101, &scene),
            [Pass::Composite]
        );
        assert!(Pass::matching("standard", 0, 0x101, &scene).is_empty());
        assert_eq!(&Pass::Composite.state(0x101).words[..14], &[0; 14]);
        assert_eq!(&Pass::Emissive.state(0x87).words[11..14], &[1, 1, 515]);
    }

    #[test]
    fn texture_declarations_and_unused_samplers_do_not_select_a_pass() {
        let mut pixel = samples(&[0, 1, 2, 6, 7, 9, 10]);
        pixel.push_str("Texture2D rsx_tex[16]; rsx_tex4.Sample(uv);");
        assert_eq!(sampled_units(&pixel), ENVIRONMENT);
        assert_eq!(
            Pass::matching("standard", 0, 0x410d, &pixel),
            [Pass::Translucent]
        );
        assert!(Pass::matching("standard", 0, 0x410d, &pixel.replace("tex4", "tex[4]")).is_empty());
        assert!(Pass::matching("standard", 0x11, 0x105, &samples(&[0])).is_empty());
    }
}
