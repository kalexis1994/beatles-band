//! Startup conditions for comparing a benchmark with an installed build.
use serde::{Deserialize, Serialize};

#[derive(Default, Serialize, Deserialize)]
pub struct Renderer {
    pub vulkan_batch_limit: Option<u32>,
    pub vulkan_recipes: Option<u32>,
    pub vulkan_prepared: Option<u32>,
    pub vulkan_warmup_ms: Option<u64>,
    pub supported_providers: Option<u32>,
    pub warmup_provider: Option<u32>,
    pub warmup_hdr: Option<bool>,
    pub active_provider: Option<u32>,
    pub active_hdr: Option<bool>,
    pub fullscreen: Option<bool>,
    pub vsync: Option<bool>,
    pub driver_hits: Option<u32>,
    pub created: Option<u32>,
    pub probed_before_warmup: Option<bool>,
}

fn field(record: &str, key: &str) -> Option<u32> {
    record
        .split_ascii_whitespace()
        .find_map(|s| s.strip_prefix(key))?
        .parse()
        .ok()
}

impl Renderer {
    pub fn observe(&mut self, line: &str) {
        if let Some(limit) = line
            .strip_prefix("[RSX vulkan] draw batching: on (up to ")
            .and_then(|value| value.strip_suffix(" draws per submission)"))
            .and_then(|value| value.parse::<u32>().ok())
            .filter(|value| *value > 0)
        {
            self.vulkan_batch_limit = Some(limit);
        } else if let Some(text) = line.strip_prefix("[vk-recipes] Prepared ") {
            let fields: Vec<_> = text.split_ascii_whitespace().collect();
            if let [
                prepared,
                "pipelines",
                "from",
                recipes,
                "recipes",
                "in",
                elapsed,
                "ms",
            ] = fields.as_slice()
                && let (Ok(count), Ok(total), Ok(ms)) = (
                    prepared.parse::<u32>(),
                    recipes.parse::<u32>(),
                    elapsed.parse::<u64>(),
                )
                && count <= total
            {
                self.vulkan_prepared = Some(count);
                self.vulkan_recipes = Some(total);
                self.vulkan_warmup_ms = Some(ms);
            }
        } else if line.starts_with("[motion] supported=") {
            self.supported_providers = field(line, "supported=");
        } else if line.starts_with("[pipelines] startup ") {
            self.warmup_provider = field(line, "provider=");
            self.warmup_hdr = field(line, "hdr=").map(|n| n != 0);
        } else if line.starts_with("[pipelines] driver_hits=") {
            self.probed_before_warmup = Some(self.supported_providers.is_some());
            self.driver_hits = field(line, "driver_hits=");
            self.created = field(line, "created=");
        } else if line.starts_with("[motion] provider=") {
            self.active_provider = field(line, "provider=");
        } else if line.starts_with("[display] output=") && field(line, "applied=") == Some(1) {
            // DXGI only logs a provider change when leaving the initial native mode.
            self.active_provider.get_or_insert(0);
            self.active_hdr = field(line, "hdr=").map(|n| n != 0);
            self.fullscreen = field(line, "fullscreen=").map(|n| n != 0);
            self.vsync = field(line, "vsync=").map(|n| n != 0);
        }
    }
}
