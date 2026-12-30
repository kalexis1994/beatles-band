//! Keep the portable summary CSV stable. Read detailed counters only for
//! complete Vulkan rows from the matching trial report.
use serde_json::Value;
use std::{fs, path::Path};

pub(super) fn summary(root: &Path, row: u32, song: &str) -> Option<String> {
    let file = fs::read(root.join(format!("row-{row:03}.json"))).ok()?;
    let result = serde_json::from_slice(&file).ok()?;
    format_row(&result, row, song)
}

fn format_row(report: &Value, row: u32, song: &str) -> Option<String> {
    let m = &report["metrics"];
    let count = m["frames"].as_u64()?;
    if report["row"] != row
        || !report["error"].is_null()
        || m["song"] != song
        || count == 0
        || m["full_passes"].as_u64()? == 0
    {
        return None;
    }
    let budget = 100. * m["over_budget"].as_u64()? as f64 / count as f64;
    let peak = &m["peaks"][0];
    let note = peak["last_note_ms"].as_f64()? / 1000.;
    let frame = peak["interval_ms"].as_f64()?;
    let translation = peak["translation_ms"].as_f64()?;
    let pipeline = peak["create_pso_ms"].as_f64()?;
    let upload = peak["texture_ms"].as_f64()?;
    let fence = peak["fence_ms"].as_f64()?;
    let acquire = peak["acquire_ms"].as_f64()?;
    let p999 = m["p999_ms"].as_f64()?;
    let invalid = m["invalid_samples"].as_u64()?;
    let drift = m["max_clock_drift_ms"]
        .as_f64()
        .map_or_else(|| "—".to_owned(), |ms| format!("{ms:.0}"));
    let name = super::escape(song);
    Some(format!(
        "<tr><td>{name}</td><td>{budget:.1}%</td><td>{p999:.1}</td><td>{drift}</td><td>{note:.1}s</td><td>{frame:.1}</td><td>{translation:.1}</td><td>{pipeline:.1}</td><td>{upload:.1}</td><td>{fence:.1}</td><td>{acquire:.1}</td><td>{invalid}</td></tr>"
    ))
}

pub(super) fn section(rows: &str) -> String {
    if rows.is_empty() {
        return String::new();
    }
    format!("<h2>Vulkan · Worst interval by song</h2>
    <p>The 60 FPS budget is 16.67 ms. Time in the song is approximate. CPU timings can overlap. A gap means a discarded telemetry record.</p>
    <p>Drift is the largest change in mixer versus note clock offset across the song, in milliseconds.</p>
    <div><table><thead><tr><th>Song</th><th>Over budget</th><th>P99.9</th><th>Drift</th><th>Position</th><th>Worst</th><th>Translate</th><th>Pipeline</th><th>Upload</th><th>Fence</th><th>Acquire</th><th>Gaps</th></tr></thead><tbody>{rows}</tbody></table></div>")
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_reports_matching_vulkan_trials() {
        let mut report = serde_json::json!({"row":3,"metrics":{"song":"track","frames":20,"full_passes":18,"over_budget":5,"p999_ms":75,"invalid_samples":0,"peaks":[{"last_note_ms":42000,"interval_ms":75,"translation_ms":20,"create_pso_ms":45,"texture_ms":1,"fence_ms":0,"acquire_ms":0}]}});
        let row = super::format_row(&report, 3, "track").unwrap_or_default();
        assert!(row.contains("25.0%") && row.contains("42.0s"));
        assert!(super::format_row(&report, 3, "other").is_none());
        report["metrics"]["full_passes"] = 0.into();
        assert!(super::format_row(&report, 3, "track").is_none());
    }
}
