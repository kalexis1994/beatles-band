//! Additional alpha-tested layers. The pre-scan schedules the translated
//! comparison once per shared pixel program. Pipeline prediction also
//! requires the actual discard instruction, layout and sampler bindings.
use super::{ALPHA, DIFFUSE, Pass};

fn detail_cutout(group: u64, blend: u64, features: u64) -> bool {
    matches!((group, blend, features), (2 | 0x22, 0x80, 0x5037))
}

pub(in crate::rsx::pipeline_cache) fn needs_material_cutout(family: &str, variation: u64) -> bool {
    let group = (variation >> 16) & 0xff;
    let blend = (variation >> 24) & 0xff;
    let features = variation & 0xffff;
    match family {
        "standard" => {
            matches!((group, blend, features), (0, 0, 0 | 1))
                || detail_cutout(group, blend, features)
        }
        "fur" => (group, blend) == (2, 0),
        _ => false,
    }
}

pub(super) fn layers(
    family: &str,
    group: u64,
    blend: u64,
    features: u64,
    mask: u32,
    units: u16,
) -> &'static [Pass] {
    use Pass::*;
    if (family, group, blend, mask, units) == ("fur", 2, 0, 0x187, 0x1001) {
        return &[CulledCutoutRgb, CutoutReplaceRgb];
    }
    if family == "particles" && (blend, mask, units) == (0, 0x309, DIFFUSE) {
        return match (group, features) {
            (1, 0x110) => &[AdditiveMaskRgb, CutoutMask, StencilWriteCutout],
            (0x21, 0x110) => &[SoftCutoutRgb, StencilWriteCutout],
            (1, _) => &[AdditiveMaskRgb],
            _ => &[],
        };
    }
    if family != "standard" {
        return &[];
    }
    match (group, blend, features, mask, units) {
        (0, 0, 0x1014, 0x187, DIFFUSE) => &[CutoutRgb],
        (1, 0, 0x110, 0x109, DIFFUSE) => &[SoftCutoutRgb, OverlayMaskRgb, OverlayCutoutRgb],
        (0x20, 0, 0x110, 0x10d, DIFFUSE) => &[CulledCutoutRgb, SoftCutoutRgb],
        (0, 0, 0x10, 0x105, DIFFUSE) => &[
            OverlayCutoutRgb,
            CulledCutoutRgb,
            CutoutMask,
            SoftCutoutRgb,
            StencilWriteSoftCutout,
        ],
        (0, 0, 0x14, 0x105, DIFFUSE) | (0x20, 0, 0x10, 0x105, DIFFUSE) => {
            &[CulledCutoutRgb, SoftCutoutRgb, CutoutRgb]
        }
        (1, 0, 0x10, 0x101, DIFFUSE) => &[OverlayCutout, SoftCutoutRgb, CulledCutoutRgb],
        (0x21, 0, 0x110, 0x109, DIFFUSE) | (0x21, 0, 0x10, 0x101, DIFFUSE) => {
            &[SoftCutoutRgb, CulledCutoutRgb]
        }
        (2, 0, 0x10, 0x105, DIFFUSE) => &[SoftCutoutRgb],
        (_, _, _, 0x4187, 7) if detail_cutout(group, blend, features) => &[CulledCutoutRgb],
        (1, ALPHA, 0x10, 0x101, DIFFUSE) => &[OverlayCutoutRgb],
        (0, 0, 0, 0x105, 0) | (0, 0, 1, 0x10d, 0) => &[OverlayCutout],
        (0 | 1, 2, 0x10, 0x101, DIFFUSE) => &[CutoutMask],
        _ => &[],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detailed_material_prepares_alpha_only_for_matching_layout_and_comparison() {
        let detail = "rsx_tex[0].Sample(uv); rsx_tex[1].Sample(uv); rsx_tex[2].Sample(uv);";
        let pixel = format!("{detail} if (!(c.a > _rsx_alpha_ref)) discard;");
        for variation in [0x0020_8002_5037, 0x0020_8022_5037] {
            assert!(needs_material_cutout("standard", variation));
            assert!(!needs_material_cutout("fur", variation));
            let select =
                |layout, source: &str| Pass::color_layers("standard", variation, layout, source);
            assert_eq!(select(0x4187, &pixel), [Pass::CulledCutoutRgb]);
            assert!(select(0x187, &pixel).is_empty());
            assert!(select(0x4187, &pixel.replace('>', "<")).is_empty());
            assert!(select(0x4187, &pixel.replace("tex[2]", "tex[5]")).is_empty());
        }
        assert!(!needs_material_cutout("standard", 0x8002_5035));
    }

    #[test]
    fn particles_keep_stencil_writes_separate_from_soft_cutouts() {
        let pixel = "rsx_tex[0].Sample(uv); if (!(c.a > _rsx_alpha_ref)) discard;";
        for variation in [0x0001_0110, 0x0021_0110] {
            let passes = Pass::color_layers("particles", variation, 0x309, pixel);
            assert!(passes.contains(&Pass::StencilWriteCutout));
            assert_eq!(
                passes.contains(&Pass::SoftCutoutRgb),
                variation == 0x0021_0110
            );
            assert_eq!(passes.contains(&Pass::CutoutMask), variation == 0x0001_0110);
            assert!(Pass::color_layers("particles", variation, 0x109, pixel).is_empty());
        }
        let state = Pass::StencilWriteCutout.state(0x309);
        assert_eq!(state.words[..2], [1, 516]);
        assert_eq!(state.words[11..14], [1, 1, 513]);
        assert_eq!(state.words[20..28], [1, 0, 519, 255, 0, 7680, 7680, 7682]);
        assert_eq!(Pass::SoftCutoutRgb.state(0x309).words[20..], [0; 12]);
    }
}
