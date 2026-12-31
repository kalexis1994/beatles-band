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
    let pacing = &m["vulkan_pacing"];
    let count_field = |key: &str| {
        pacing[key]
            .as_u64()
            .map_or_else(|| "—".to_owned(), |n| n.to_string())
    };
    let batch = m["renderer"]["vulkan_batch_limit"]
        .as_u64()
        .map_or_else(|| "—".to_owned(), |n| n.to_string());
    let fence_frames = count_field("fence_frames_at_least_1_ms");
    let blocked = m["blocked_ms"]
        .as_f64()
        .map_or_else(|| "—".to_owned(), |ms| format!("{ms:.2}"));
    let programs = count_field("program_work");
    let waits = count_field("upload_or_wait");
    let other = draw_breakdown(pacing, count_field("other"));
    let long = count_field("other_over_33_ms");
    let residual = pacing["other_peaks"][0]["interval_ms"]
        .as_f64()
        .map_or_else(|| "—".to_owned(), |ms| format!("{ms:.1}"));
    let vertices = reuse_rate(&m["vulkan_mesh_bytes"]);
    let reuse = reuse_rate(&m["vulkan_descriptors"]);
    let name = super::escape(song);
    Some(format!(
        "<tr><td>{name}</td><td>{budget:.1}%</td><td>{batch}</td><td>{fence_frames}</td><td>{blocked}</td><td>{programs}</td><td>{waits}</td><td>{other}</td><td>{long}</td><td>{residual}</td><td>{p999:.1}</td><td>{drift}</td><td>{note:.1}s</td><td>{frame:.1}</td><td>{translation:.1}</td><td>{pipeline:.1}</td><td>{upload:.1}</td><td>{fence:.1}</td><td>{acquire:.1}</td><td>{invalid}</td><td>{reuse}</td><td>{vertices}</td></tr>"
    ))
}

fn reuse_rate(counters: &Value) -> String {
    match (counters["reused"].as_u64(), counters["requests"].as_u64()) {
        (Some(hits), Some(total)) if total > 0 && hits <= total => {
            let rate = 100. * hits as f64 / total as f64;
            format!("{rate:.1}% ({hits}/{total})")
        }
        _ => "—".to_owned(),
    }
}

fn draw_breakdown(pacing: &Value, count: String) -> String {
    use std::fmt::Write as _;
    let Some(bands) = pacing["by_draw_count"].as_array().filter(|a| a.len() == 6) else {
        return count;
    };
    let mut lines = String::new();
    for (band, label) in
        bands
            .iter()
            .zip(["0–99", "100–199", "200–299", "300–399", "400–499", "500+"])
    {
        if let (Some(frames), Some(late), Some(ms)) = (
            band["frames"].as_u64(),
            band["late"].as_u64(),
            band["elapsed_ms"].as_f64(),
        ) && frames > 0
            && late <= frames
            && ms > 0.
        {
            let mean = ms / frames as f64;
            let rate = 100. * late as f64 / frames as f64;
            let _ = write!(
                lines,
                "<br>{label} draws · {mean:.2} ms · {late}/{frames} late ({rate:.1}%)"
            );
        }
    }
    if lines.is_empty() {
        return count;
    }
    format!("<details><summary>{count}</summary>{lines}</details>")
}

pub(super) fn section(rows: &str) -> String {
    if rows.is_empty() {
        return String::new();
    }
    format!("<h2>Vulkan · Worst interval by song</h2>
    <p>The 60 FPS budget is 16.67 ms. Time in the song is approximate. CPU timings can overlap. A gap means a discarded telemetry record.</p>
    <p>Expand Other to see the mean frame time and late fraction by draw count. The denominator includes on-time frames with the same filters.</p>
    <p>Drift is the largest change in mixer versus note clock offset across the song, in milliseconds.</p>
    <p>Late frames are counted once, in order. Programs includes shader preparation or pipeline creation. Transfer/wait requires at least 1 ms in an upload or a single synchronization or presentation step. Other covers the remaining late frames. These counters show overlap, not causality.</p>
    <p>Reuse covers the interval between the first and last valid samples in gameplay. Vertex totals include only meshes admitted to the resident buffer. A dash means no comparable samples.</p>
    <p>Batch is the configured draw limit. Fence counts include every interval with at least 1 ms of graphics fence waits. The total includes shorter waits too.</p>
    <div><table><thead><tr><th>Song</th><th>Over budget</th><th>Batch</th><th>Fence ≥1 ms</th><th>Total fence (ms)</th><th>Programs</th><th>Transfer/wait</th><th>Other</th><th>Other &gt;33.33 ms</th><th>Other max (ms)</th><th>P99.9</th><th>Drift</th><th>Position</th><th>Worst</th><th>Translate</th><th>Pipeline</th><th>Upload</th><th>Fence</th><th>Acquire</th><th>Gaps</th><th>Descriptor reuse</th><th>Resident vertex bytes reused</th></tr></thead><tbody>{rows}</tbody></table></div>")
}

#[cfg(test)]
mod tests {
    #[test]
    fn distinguishes_zero_descriptor_hits_from_missing_samples() {
        use super::reuse_rate;
        use serde_json::json;
        assert_eq!(reuse_rate(&json!(null)), "—");
        assert_eq!(reuse_rate(&json!({"requests":0,"reused":0})), "—");
        assert_eq!(reuse_rate(&json!({"requests":1,"reused":2})), "—");
        assert_eq!(reuse_rate(&json!({"requests":8,"reused":0})), "0.0% (0/8)");
        assert_eq!(reuse_rate(&json!({"requests":8,"reused":5})), "62.5% (5/8)");
    }

    #[test]
    fn draw_details_skip_empty_bands_and_preserve_older_counts() {
        let mut pacing = serde_json::json!({});
        assert_eq!(super::draw_breakdown(&pacing, "3".into()), "3");
        pacing["by_draw_count"] =
            serde_json::json!([{}, {}, {}, {"frames": 4, "late": 3, "elapsed_ms": 72.}, {}, {}]);
        let html = super::draw_breakdown(&pacing, "3".into());
        assert!(html.contains("300–399 draws · 18.00 ms · 3/4 late (75.0%)"));
        assert!(!html.contains("500+"));
    }

    #[test]
    fn only_reports_matching_vulkan_trials() {
        let mut report = serde_json::json!({"row":3,"metrics":{"song":"track","frames":20,"full_passes":18,"over_budget":5,"p999_ms":75,"invalid_samples":0,"peaks":[{"last_note_ms":42000,"interval_ms":75,"translation_ms":20,"create_pso_ms":45,"texture_ms":1,"fence_ms":0,"acquire_ms":0}]}});
        let row = super::format_row(&report, 3, "track").unwrap_or_default();
        assert!(row.contains("25.0%") && row.contains("42.0s"));
        assert!(row.contains("<td>—</td>"));
        report["metrics"]["vulkan_pacing"] = serde_json::json!({"program_work":2,"upload_or_wait":0,"other":3,"other_over_33_ms":1,"other_peaks":[{"interval_ms":42.13}]});
        let row = super::format_row(&report, 3, "track").unwrap_or_default();
        assert!(row.contains("<td>2</td><td>0</td><td>3</td><td>1</td><td>42.1</td>"));
        report["metrics"]["renderer"] = serde_json::json!({"vulkan_batch_limit":1024});
        report["metrics"]["blocked_ms"] = 12.34.into();
        report["metrics"]["vulkan_pacing"]["fence_frames_at_least_1_ms"] = 4.into();
        let row = super::format_row(&report, 3, "track").unwrap_or_default();
        assert!(row.contains("<td>1024</td><td>4</td><td>12.34</td>"));
        report["metrics"]["vulkan_mesh_bytes"] = serde_json::json!({"requests":2048,"reused":1536});
        let row = super::format_row(&report, 3, "track").unwrap_or_default();
        assert!(row.contains("75.0% (1536/2048)"));
        assert!(super::format_row(&report, 3, "other").is_none());
        report["metrics"]["full_passes"] = 0.into();
        assert!(super::format_row(&report, 3, "track").is_none());
    }
}
