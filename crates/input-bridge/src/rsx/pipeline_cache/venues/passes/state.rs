//! Encode a pass into the same normalized RSX words used by the live cache.
//! Disabled tests leave their dependent words zero. The stencil reference
//! and alpha threshold are supplied by the draw, outside the pipeline key.
use super::{GREATER, Pass, PipelineState};

const ONE: u32 = 1;
const SRC_ALPHA: u32 = 0x302;
const ADD: u32 = 0x8006;
const MAX: u32 = 0x8008;
const SOLID: [u32; 7] = [0; 7];

const fn blend(source: u32, destination: u32, operation: u32) -> [u32; 7] {
    [1, source, destination, ONE, ONE, operation, MAX]
}

const PRESERVE: [u32; 7] = blend(0, ONE, ADD);
const REPLACE: [u32; 7] = blend(ONE, 0, ADD);
const MODULATE: [u32; 7] = blend(0, 0x300, ADD);
const LIGHT: [u32; 7] = blend(SRC_ALPHA, ONE, ADD);
const ALPHA: [u32; 7] = blend(SRC_ALPHA, 0x303, ADD);
const REVERSE: [u32; 7] = blend(ONE, ONE, 0x800b);
const GLOW: [u32; 7] = blend(ONE, ONE, ADD);

const DISABLED: [u32; 3] = [0; 3];
const READ_LESS: [u32; 3] = [1, 0, 0x201];
const READ_LEQUAL: [u32; 3] = [1, 0, 0x203];
const WRITE_LESS: [u32; 3] = [1, 1, 0x201];
const WRITE_LEQUAL: [u32; 3] = [1, 1, 0x203];
const WRITE_ALWAYS: [u32; 3] = [1, 1, 0x207];

const BOTH: [u32; 2] = [0, 0];
const CULL_FRONT: [u32; 2] = [1, 0x404];
const CULL_BACK: [u32; 2] = [1, 0x405];
const RGB: u32 = 0x00010101;
const RGBA: u32 = 0x01010101;
const ALPHA_ONLY: u32 = 0x01000000;

impl Pass {
    pub(in crate::rsx::pipeline_cache::venues) fn state(
        self,
        attribute_mask: u32,
    ) -> PipelineState {
        use Pass::*;
        let (blend, depth, cull, channels) = match self {
            Opaque | StencilWriteOpaque => (SOLID, WRITE_LESS, CULL_BACK, RGBA),
            TwoSidedOpaque => (SOLID, WRITE_LESS, BOTH, RGBA),
            OpaqueAlways => (SOLID, WRITE_ALWAYS, CULL_BACK, RGBA),
            Translucent | CulledCutoutRgb | StencilWriteTranslucent | StencilWriteCutout => {
                (ALPHA, WRITE_LESS, CULL_BACK, RGB)
            }
            TwoSidedTranslucent | CutoutRgb => (ALPHA, WRITE_LESS, BOTH, RGB),
            Cutout => (ALPHA, WRITE_LESS, BOTH, RGBA),
            AlphaOverlay => (ALPHA, WRITE_ALWAYS, CULL_BACK, RGBA),
            SoftOverlay => (ALPHA, READ_LEQUAL, CULL_BACK, RGBA),
            SoftOverlayRgb
            | SoftCutoutRgb
            | StencilWriteSoftOverlay
            | StencilWriteSoftCutout
            | StencilTestSoftOverlay => (ALPHA, READ_LEQUAL, CULL_BACK, RGB),
            AdditiveParticle | StencilTestAdditive => (LIGHT, READ_LEQUAL, CULL_BACK, RGB),
            Modulate => (MODULATE, READ_LEQUAL, CULL_BACK, RGBA),
            Glow => (GLOW, WRITE_LESS, CULL_BACK, RGBA),
            Emissive => (LIGHT, WRITE_LEQUAL, CULL_BACK, RGB),
            LightSprite => (LIGHT, READ_LEQUAL, BOTH, RGB),
            BackgroundLight | AdditiveOverlay => (LIGHT, DISABLED, CULL_BACK, RGBA),
            MultiMesh | OverlayCutoutRgb => (ALPHA, DISABLED, CULL_BACK, RGB),
            Composite => (SOLID, DISABLED, CULL_BACK, RGBA),
            Overlay | OverlayCutout => (ALPHA, DISABLED, CULL_BACK, RGBA),
            AdditiveOverlayRgb => (LIGHT, DISABLED, CULL_BACK, RGB),
            TwoSidedAdditiveRgb => (LIGHT, DISABLED, BOTH, RGB),
            SoftLight => (LIGHT, READ_LEQUAL, CULL_BACK, RGBA),
            MeshLight => (LIGHT, WRITE_LESS, CULL_BACK, RGB),
            GlowOverlay => (GLOW, DISABLED, CULL_BACK, RGBA),
            FrontCulledVolume => (GLOW, DISABLED, CULL_FRONT, RGBA),
            TwoSidedVolume => (GLOW, DISABLED, BOTH, RGBA),
            SoftGlow => (GLOW, READ_LEQUAL, CULL_BACK, RGBA),
            OverlayMaskRgb => (ALPHA, WRITE_ALWAYS, CULL_BACK, RGB),
            AdditiveMaskRgb => (LIGHT, WRITE_ALWAYS, CULL_BACK, RGB),
            SoftOpaque => (SOLID, READ_LEQUAL, CULL_BACK, RGBA),
            SurfaceModulate | StencilTestModulate => (MODULATE, WRITE_LESS, CULL_BACK, RGBA),
            DepthMask => (PRESERVE, WRITE_LESS, CULL_BACK, RGBA),
            DepthModulate => (MODULATE, WRITE_LEQUAL, CULL_BACK, RGBA),
            AlphaMask => (SOLID, READ_LESS, CULL_BACK, ALPHA_ONLY),
            CutoutMask => (SOLID, WRITE_LESS, CULL_BACK, RGB),
            ReplaceRgb | CutoutReplaceRgb => (REPLACE, WRITE_LESS, CULL_BACK, RGB),
            TwoSidedOverlay => (ALPHA, DISABLED, BOTH, RGBA),
            TranslucentRgba => (ALPHA, WRITE_LESS, CULL_BACK, RGBA),
            SurfaceOverlay => (ALPHA, WRITE_LEQUAL, CULL_BACK, RGB),
            TwoSidedSoftOverlay => (ALPHA, READ_LEQUAL, BOTH, RGBA),
            TwoSidedSoftOverlayRgb => (ALPHA, READ_LEQUAL, BOTH, RGB),
            TwoSidedSoftLight => (LIGHT, READ_LEQUAL, BOTH, RGBA),
            TwoSidedModulate => (MODULATE, READ_LEQUAL, BOTH, RGBA),
            OverlayModulate => (MODULATE, DISABLED, CULL_BACK, RGBA),
            ReverseSubtract => (REVERSE, READ_LEQUAL, CULL_BACK, RGBA),
            TwoSidedReverseSubtract => (REVERSE, READ_LEQUAL, BOTH, RGBA),
        };
        let mut words = [0; 32];
        if self.tests_alpha() {
            words[0..2].copy_from_slice(&[1, GREATER]);
        }
        words[4..11].copy_from_slice(&blend);
        words[11..14].copy_from_slice(&depth);
        words[14..16].copy_from_slice(&cull);
        words[16] = 0x901; // Counterclockwise
        words[17] = channels;
        words[19] = 1; // One non-FP16 render target
        words[20..28].copy_from_slice(&self.stencil());
        PipelineState {
            words,
            attribute_mask,
        }
    }

    fn tests_alpha(self) -> bool {
        use Pass::*;
        matches!(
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
                | StencilWriteCutout
                | StencilWriteSoftCutout
        )
    }

    fn stencil(self) -> [u32; 8] {
        use Pass::*;
        const ALWAYS: u32 = 0x207;
        const NOT_EQUAL: u32 = 0x205;
        const KEEP: u32 = 0x1e00;
        const INCREMENT: u32 = 0x1e02;
        let (comparison, pass) = match self {
            StencilWriteOpaque
            | StencilWriteTranslucent
            | StencilWriteCutout
            | StencilWriteSoftOverlay
            | StencilWriteSoftCutout => (ALWAYS, INCREMENT),
            StencilTestSoftOverlay | StencilTestAdditive | StencilTestModulate => (NOT_EQUAL, KEEP),
            _ => return [0; 8],
        };
        [1, 0, comparison, 0xff, 0, KEEP, KEEP, pass]
    }
}

#[cfg(test)]
mod tests {
    use super::Pass;
    use crate::rsx::pipeline_cache::render_state;

    #[test]
    fn subtractive_lights_and_stencil_readers_preserve_normalized_draw_state() {
        let pixel = "rsx_tex[0].Sample(uv);";
        let lights = Pass::color_layers("standard", 0x410010, 0x101, pixel);
        for (pass, cull) in [
            (Pass::ReverseSubtract, [1, 1029]),
            (Pass::TwoSidedReverseSubtract, [0, 0]),
        ] {
            assert!(lights.contains(&pass));
            let state = pass.state(0x101);
            assert_eq!(state.words[4..11], [1, 1, 1, 1, 1, 32779, 32776]);
            assert_eq!(state.words[14..16], cull);
        }
        let state = Pass::StencilTestSoftOverlay.state(0x101);
        assert_eq!(state.words[20..28], [1, 0, 517, 255, 0, 7680, 7680, 7680]);
        let mut normalized = state.words;
        render_state::normalize(&mut normalized);
        assert_eq!(state.words, normalized);
        assert!(!Pass::StencilTestSoftOverlay.writes_motion());
        assert!(Pass::StencilWriteOpaque.writes_motion());
    }

    #[test]
    fn shadowed_fur_requires_both_samplers_and_preserves_destination_alpha() {
        let select = |pixel: &str| Pass::color_layers("fur", 0x0004_1002_1010, 0x187, pixel);
        assert!(select("rsx_tex[0].Sample(uv);").is_empty());
        let passes = select("rsx_tex[0].Sample(uv); rsx_tex[12].Sample(uv);");
        assert_eq!(passes, [Pass::Translucent, Pass::ReplaceRgb]);
        for (pass, factors) in passes.iter().zip([[770, 771], [1, 0]]) {
            let state = pass.state(0x187);
            assert_eq!(state.words[5..7], factors);
            assert_eq!(state.words[17], 0x10101);
        }
    }
}
