//! Schedule by material use before applying the slot and source budgets.
//! Source ordering breaks ties only within a tier. A shared shader pair
//! keeps the earliest tier of any material which requests that exact pass.
use super::{StageMaterials, Usage, attribute_mask, passes::Pass};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub(super) enum Priority {
    Shared,
    Transition,
    Venue,
    Specialized,
}

impl Priority {
    pub(super) fn classify(family: &str, variation: u64, attributes: u32) -> Self {
        let group = (variation >> 16) & 0xff;
        let features = (variation >> 24) & 0xff;
        // The same unlit layers and light volumes recur across venues.
        if family != "standard" || matches!(group, 0x01 | 0x41) {
            return Self::Shared;
        }
        // Combined lighting permutations and secondary mesh layouts are
        // considerably more numerous than the common performer passes.
        if matches!((group, features), (0x42 | 0x62, 0x30))
            || (group == 0x62 && features == 0 && attributes != 0x4187)
        {
            return Self::Specialized;
        }
        // Performer geometry arrives in bursts when a new scene appears.
        if group == 0x42 || matches!((group, attributes), (0x62, 0x4187) | (0x52, 0x187 | 0x4187)) {
            return Self::Transition;
        }
        // Defer uncommon lighting permutations of general-purpose props.
        // These are still available if the higher tiers fit.
        match (group, features) {
            (0x40 | 0x20, 0 | 0x10 | 0x20) | (0x40, 0x30 | 0x40) => Self::Venue,
            (0x20, 0x04) if attributes == 0x105 => Self::Venue,
            (0x40, 0x11) if attributes == 0x410d => Self::Venue,
            (0x62, 0x40) if attributes == 0x10d => Self::Venue,
            (0x40 | 0x20 | 0x52 | 0x62, _) => Self::Specialized,
            _ => Self::Venue,
        }
    }
}

// Ordering also promotes an import-only pass to disc use when the two
// catalogs overlap. Companion programs already have adapted pixel sources.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub(super) enum Binding {
    Companion,
    Disc(Priority),
    ImportOnly,
}

pub(super) struct Candidate<'a> {
    pub vertex: &'a String,
    pub pixel: &'a String,
    pub mask: u32,
    pub pass: Pass,
    pub companion: bool,
}

impl StageMaterials {
    /// Bucket borrowed keys so an unselected program never allocates shader
    /// strings or builds a motion variant. Preserve deterministic ties.
    pub(super) fn ranked(&self, usage: Usage) -> impl Iterator<Item = Candidate<'_>> {
        let mut buckets: [Vec<_>; Priority::Specialized as usize + 1] = Default::default();
        for (vertex, pixels) in &self.pairs {
            let Some(mask) = attribute_mask(vertex) else {
                continue;
            };
            for (pixel, passes) in pixels {
                for (&pass, &binding) in passes {
                    let tier = match (usage, binding) {
                        (Usage::Disc, Binding::Disc(priority)) => priority,
                        (Usage::Disc, Binding::Companion) if self.hdr => Priority::Shared,
                        (Usage::ImportOnly, Binding::ImportOnly) => Priority::Venue,
                        _ => continue,
                    };
                    buckets[tier as usize].push(Candidate {
                        vertex,
                        pixel,
                        mask,
                        pass,
                        companion: binding == Binding::Companion,
                    });
                }
            }
        }
        buckets.into_iter().flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::super::{MAX_SOURCE_BYTES, Prepared};
    use super::*;

    #[test]
    fn venue_layers_and_performer_detail_precede_secondary_lighting() {
        let mut materials = StageMaterials::default();
        let pixel = b"rsx_tex[0].Sample(uv);";
        for features in [0x10, 0x14] {
            materials.observe(
                "standard",
                0x0420_0000 | features,
                b":ATTR0;:ATTR2;:ATTR8;",
                pixel,
            );
        }
        let passes: Vec<_> = materials.ranked(Usage::Disc).map(|c| c.pass).collect();
        assert!(passes.contains(&Pass::SoftOverlayRgb));
        let secondary = Priority::classify("standard", 0x3042_5037, 0x4187);
        assert!(Priority::classify("standard", 0x0420_0010, 0x105) < secondary);
        assert!(Priority::classify("standard", 0x0052_5037, 0x4187) < secondary);
        assert_eq!(
            Priority::classify("standard", 0x0420_0010, 0x410d),
            Priority::Specialized
        );
    }

    #[test]
    fn limited_budget_favors_shared_and_transition_passes_then_skips_learned_ones() {
        let mut materials = StageMaterials::default();
        let vertex = ":ATTR0;:ATTR2;:ATTR8;";
        for (variation, pixel) in [
            (0x1062_0000, "a"),
            (0x0040_0000, "b"),
            (0x0042_0000, "y"),
            (0x0001_0000, "z"),
        ] {
            let tier = Priority::classify("standard", variation, 0x105);
            materials.insert(vertex, pixel, &[Pass::Opaque], Binding::Disc(tier));
        }
        let encoded = serde_json::to_vec(&materials).unwrap();
        let restored: StageMaterials = serde_json::from_slice(&encoded).unwrap();
        let mut cache = Prepared::<()>::new();
        for expected in ["z", "y", "b", "a"] {
            cache.bytes = MAX_SOURCE_BYTES - 4 * (vertex.len() + 1);
            let recipes = restored.candidates(&cache, Usage::Disc);
            assert_eq!(recipes.len(), 1);
            assert_eq!(recipes[0].pixel, expected);
            cache.insert(recipes[0].clone(), ());
        }
        assert!(restored.candidates(&cache, Usage::Disc).is_empty());
    }

    #[test]
    fn promotion_is_order_independent_and_specific_to_the_fixed_state() {
        use Priority::*;
        for tiers in [[Specialized, Shared], [Shared, Specialized]] {
            let mut materials = StageMaterials::default();
            for tier in tiers {
                materials.insert(":ATTR0;", "a", &[Pass::Opaque], Binding::Disc(tier));
            }
            materials.insert(":ATTR0;", "a", &[Pass::Overlay], Binding::Disc(Specialized));
            materials.insert(":ATTR0;", "z", &[Pass::Opaque], Binding::Disc(Transition));
            materials.insert(":ATTR0;", "x", &[Pass::Overlay], Binding::Companion);
            let order = |index: &StageMaterials| {
                index
                    .ranked(Usage::Disc)
                    .map(|item| item.pixel.as_str())
                    .collect::<String>()
            };
            assert_eq!(order(&materials), "aza");
            materials.hdr = true;
            assert_eq!(order(&materials), "axza");
        }
    }

    #[test]
    fn alpha_tested_sprites_use_their_own_masks() {
        let pixel = "rsx_tex[0].Sample(uv); if (!(c.a > _rsx_alpha_ref)) discard;";
        assert_eq!(
            Pass::color_layers("standard", 0x0001_0110, 0x109, pixel),
            &[
                Pass::SoftCutoutRgb,
                Pass::OverlayMaskRgb,
                Pass::OverlayCutoutRgb
            ]
        );
        assert_eq!(
            Pass::color_layers("particles", 0x0001_0000, 0x309, pixel),
            &[Pass::AdditiveMaskRgb]
        );
        assert!(Pass::color_layers("particles", 0x0001_0000, 0x109, pixel).is_empty());
    }
}
