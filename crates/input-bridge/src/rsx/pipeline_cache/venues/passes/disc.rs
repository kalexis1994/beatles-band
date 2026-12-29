//! Predict fixed states from S3SP families, input layouts and sampler bindings.
//! Treat every state as a candidate. A program can serve multiple passes.
use super::{
    DIFFUSE, LIGHTING, LIT_DETAIL, LIT_DETAIL_NORMAL, LIT_DIFFUSE, Pass, SHADOWED_DETAIL_NORMAL,
    SHADOWED_DIFFUSE, sampled_units,
};

pub(super) const LIT_NORMAL: u16 = LIT_DIFFUSE | (1 << 2);
pub(super) const SHADOWED_NORMAL: u16 = SHADOWED_DIFFUSE | (1 << 2);
const SHADOWED: u16 = SHADOWED_DIFFUSE & !DIFFUSE;

impl Pass {
    /// The translator can declare four outputs even when only one is bound.
    /// Only translated materials reach this classifier, before output adaptation.
    pub(in crate::rsx::pipeline_cache::venues) fn disc(
        family: &str,
        variation: u64,
        attributes: u32,
        pixel: &str,
    ) -> &'static [Self] {
        use Pass::*;
        if pixel.contains("rsx_tex[4].Sample") {
            return &[];
        }
        let group = (variation >> 16) & 0xff;
        let units = sampled_units(pixel);
        if pixel.contains("discard;") {
            if !pixel.contains(".a > _rsx_alpha_ref") {
                return &[];
            }
            return match (family, group, attributes, units) {
                ("standard", 0x20, 0x410d, LIT_DETAIL_NORMAL | SHADOWED_DETAIL_NORMAL)
                | ("particles", 1 | 0x21, 0x309, DIFFUSE) => &[CulledCutoutRgb],
                ("standard", 0, 0x187, LIT_NORMAL | SHADOWED_NORMAL) => &[CutoutRgb],
                ("standard", 0, 0x105, DIFFUSE) if variation & 0xffff == 0x10 => &[CutoutRgb],
                _ => &[],
            };
        }
        match (family, group, attributes, units) {
            ("blur", 1, 0x101, DIFFUSE) => return &[Composite],
            ("particles", 1, 0x309, DIFFUSE) => return &[SoftOverlay, AdditiveParticle],
            ("standard", ..) if matches!(units & LIGHTING, 0 | LIGHTING) => {}
            _ => return &[],
        }
        match (group, attributes, units) {
            (0, 0x105, DIFFUSE) if variation & 0xffff == 0x10 => return &[SoftOverlayRgb],
            (1, 0x101, DIFFUSE) => return &[SoftOverlayRgb, Translucent, Composite],
            (2, 0x00d | 0x087, DIFFUSE | LIT_DIFFUSE | SHADOWED_DIFFUSE) => return &[Emissive],
            (2, 0x187, 0 | LIGHTING | SHADOWED) => return &[Translucent],
            (0x20, 0x105, 0 | DIFFUSE | 0x11)
            | (0x20, 0x10d, 0 | DIFFUSE | LIT_DIFFUSE | SHADOWED_DIFFUSE)
            | (0x20, 0x410d, 0x17 | LIT_DETAIL_NORMAL | 0x497 | SHADOWED_DETAIL_NORMAL) => {
                return &[Translucent];
            }
            (0x40, 0x105, 0 | DIFFUSE)
                if variation & 0xff00_ffff == 0 || variation & 0xff00_ffff == 0x10 =>
            {
                return &[Opaque, TwoSidedOpaque];
            }
            (0x40, 0x410d, 7) if variation & 0xff00_ffff == 0x37 => {
                return &[Opaque, TwoSidedOpaque];
            }
            (0x41, 0x101, 0 | DIFFUSE) => return &[Opaque, Modulate],
            (0x62, 0x4187, 7) => return &[Opaque, TwoSidedOpaque],
            (0x42, 0x187, DIFFUSE) if variation & 0xff00_ffff == 0x1000_1014 => {
                return &[Opaque, TwoSidedOpaque];
            }
            (0x42, 0x4187, 7 | LIT_DETAIL_NORMAL | SHADOWED_DETAIL_NORMAL) => {
                return &[Opaque, TwoSidedOpaque];
            }
            _ => {}
        }
        let opaque = match (group, attributes) {
            (0x42 | 0x52 | 0x62, 0x187 | 0x4187 | 0x105 | 0x10d | 0x410d) => true,
            (0x41, 0x109) => units <= DIFFUSE,
            (0x50, 0x410d) => matches!(units, LIT_DETAIL | 0x48f),
            (0x72, 0x4187) => units == 7,
            (0x72, 0x187) => matches!(units, DIFFUSE | 0x11),
            (0x40, 0x187) => units <= DIFFUSE && matches!((variation >> 24) & 0xff, 0 | 0x40),
            (0x70, 0x105) => units == 0x11,
            // The general-purpose mesh group also contains special effects.
            // Limit it to the texture layouts used by solid props.
            (0x40, 0x105) => units <= DIFFUSE,
            (0x40, 0x10d) => matches!(
                units,
                0 | DIFFUSE | 5 | 9 | 0x15 | LIGHTING | LIT_DIFFUSE | LIT_NORMAL | 0x495
            ),
            (0x40, 0x410d) => matches!(
                units,
                0x03 | 0x07
                    | 0x0b
                    | 0x0f
                    | 0x13
                    | 0x17
                    | LIT_DETAIL
                    | LIT_DETAIL_NORMAL
                    | super::ENVIRONMENT
                    | 0x4487
                    | 0x497
                    | 0x7e3
            ),
            _ => false,
        };
        if opaque { &[Opaque] } else { &[] }
    }
}
