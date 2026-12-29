//! Reduced postprocess passes omit inputs required by the full color grade.
//! S3SP flags alone are ambiguous. Pair them with the samplers actually read.
const COLOR: u16 = 1 << 6;
const LIGHT: u16 = 1 << 7;
const DEPTH: u16 = 1 << 9;
const AUXILIARY: u16 = 1 << 13;
const EXTENDED: u16 = 1 << 14;
const LIT_COLOR: u16 = COLOR | LIGHT | (1 << 11);
const FOCUS: u16 = LIT_COLOR | DEPTH | (1 << 8);
const AUX_FOCUS: u16 = FOCUS | AUXILIARY;
const WIDE_FOCUS: u16 = AUX_FOCUS | EXTENDED;
const COLOR_WITH_AUX: u16 = LIT_COLOR | AUXILIARY;
const WIDE_COLOR: u16 = LIT_COLOR | EXTENDED | AUXILIARY;

/// A depth-like read can bind to an ordinary surface when the draw does
/// not supply the packed-depth constants. Keep both shader keys available.
pub(in crate::rsx::pipeline_cache) fn needs_native_sample(units: u16) -> bool {
    units == AUX_FOCUS
}

pub(in crate::rsx::pipeline_cache) fn color_only(units: u16) -> bool {
    units == COLOR || units == (COLOR | AUXILIARY)
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub(super) enum Tier {
    Base,
    Extended,
}

pub(super) fn classify(variation: u64, units: u16) -> Option<Tier> {
    if units & COLOR == 0 {
        return None;
    }
    let group = (variation >> 16) & 0xff;
    let mode = variation >> 24;
    let features = variation as u16;
    // Original low-feature passes, including the single-target HDR intermediates.
    if matches!(group, 0x20 | 0x24)
        && matches!(mode, 0..=2 | 0x1000 | 0x1001)
        && features & 0x7fe1 == 0
        && units & (DEPTH | LIGHT) != 0
    {
        return Some(Tier::Base);
    }

    // Treat feature bits as groups. The depth decoder must still validate
    // each individual packed sample before a recipe can enter the catalog.
    let supported = match (group, mode, features, units) {
        (0x20, 0, 0 | 4, _) => color_only(units),
        (0x20, 0, 0x3c, WIDE_FOCUS) => true,
        (0 | 0x20, 0 | 1, flags, COLOR_WITH_AUX | AUX_FOCUS | WIDE_FOCUS) => flags & !0x2a == 0x94,
        (0x20 | 0x24, 0, 0x34, WIDE_COLOR | 0x78e0) => true,
        (0x20, 0x1001, flags, 0x4bc0 | WIDE_FOCUS) => flags & !0x8004 == 0x3a,
        (0x24, 0x1000 | 0x1001, 0x38, 0x5be0) => true,
        (0x60, 0, 0x14 | 0x1c, 0x6ac0 | WIDE_FOCUS) => true,
        (0x64, 0x1000 | 0x1001, 0x18 | 0x8018, 0x5be0) => true,
        (0xa4, 0 | 1, 0x801a, 0x5be0) => true,
        (0x20 | 0x24, 0 | 1, flags, 0x08c2 | 0x0bc2 | 0x18e2 | 0x5be2) => flags & !0xa == 0x110,
        _ => false,
    };
    supported.then_some(Tier::Extended)
}
