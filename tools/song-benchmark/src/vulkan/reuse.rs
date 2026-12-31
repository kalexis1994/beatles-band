//! Report only the interval between in-song snapshots. The renderer counters
//! include menus and are sampled less often than presentations.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reuse {
    pub reused: u64,
    pub requests: u64,
}

impl Reuse {
    fn parse(line: &str, unit: &str) -> Option<Self> {
        let (hits, total) = line.strip_suffix(unit)?.split_once(" reused of ")?;
        let reused = hits.parse().ok()?;
        let requests = total.parse().ok()?;
        (reused <= requests).then_some(Self { reused, requests })
    }

    fn since(self, previous: Self) -> Option<Self> {
        let reused = self.reused.checked_sub(previous.reused)?;
        let requests = self.requests.checked_sub(previous.requests)?;
        (requests > 0 && reused <= requests).then_some(Self { reused, requests })
    }
}

#[derive(Default)]
pub struct Samples {
    first: Option<Reuse>,
    previous: Option<Reuse>,
}

impl Samples {
    /// Start a new interval after a counter reset or impossible delta.
    pub fn observe(&mut self, line: &str, unit: &str) -> Option<Reuse> {
        let now = Reuse::parse(line, unit)?;
        let first = *self.first.get_or_insert(now);
        let previous = self.previous.replace(now)?;
        if now.since(previous).is_none() {
            self.first = Some(now);
            return None;
        }
        now.since(first)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measures_only_requests_between_gameplay_samples() {
        let mut metrics = crate::metrics::Metrics::default();
        metrics.sample("[RSX vulkan] material descriptors: 3200 reused of 4096 requests");
        assert_eq!(metrics.vulkan_descriptors, None);
        metrics.sample("[RSX vulkan] material descriptors: 3200 reused of 8192 requests");
        assert_eq!(
            metrics.vulkan_descriptors,
            Some(Reuse {
                reused: 0,
                requests: 4096
            })
        );
        metrics.sample("[RSX vulkan] material descriptors: 5248 reused of 12288 requests");
        assert_eq!(
            metrics.vulkan_descriptors,
            Some(Reuse {
                reused: 2048,
                requests: 8192
            })
        );
    }

    #[test]
    fn vertex_bytes_and_descriptor_counts_use_independent_baselines() {
        let mut metrics = crate::metrics::Metrics::default();
        metrics.sample("[RSX vulkan] resident vertices: 512 reused of 1024 bytes");
        metrics.sample("[RSX vulkan] material descriptors: 1 reused of 6 requests");
        metrics.sample("[RSX vulkan] resident vertices: 768 reused of 1280 requests");
        metrics.sample("[RSX vulkan] resident vertices: 816 reused of 1536 bytes");
        assert_eq!(metrics.vulkan_descriptors, None);
        assert_eq!(
            metrics.vulkan_mesh_bytes,
            Some(Reuse {
                reused: 304,
                requests: 512
            })
        );
    }

    #[test]
    fn rejects_corrupt_counters_and_starts_over_after_reset() {
        let mut samples = Samples::default();
        for line in [
            "junk",
            "200 reused of 10 requests",
            "1 reused of 5 requests",
            "9 reused of 10 requests",
            "0 reused of 1 requests",
        ] {
            assert_eq!(samples.observe(line, " requests"), None);
        }
        assert_eq!(
            samples.observe("5 reused of 6 requests", " requests"),
            Some(Reuse {
                reused: 5,
                requests: 5
            })
        );
    }
}
