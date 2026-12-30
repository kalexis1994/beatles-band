//! Compare complete runs by song symbol. Catalog rows can move between builds.
use std::{collections::BTreeMap, fmt::Write as _, fs, path::Path};

struct Sample {
    row: u32,
    frames: u64,
    p99_ms: f64,
    worst_ms: f64,
    stalls: u64,
    compiles: u64,
    misses: u64,
}

impl Sample {
    fn parse(fields: &[&str]) -> Option<Self> {
        if fields.len() != 13 || fields[2] != "complete" {
            return None;
        }
        let duration = |field: &str| {
            field
                .parse::<f64>()
                .ok()
                .filter(|ms| ms.is_finite() && *ms >= 0.0)
        };
        Some(Self {
            row: fields[0].parse().ok()?,
            frames: fields[4].parse().ok()?,
            p99_ms: duration(fields[7])?,
            worst_ms: duration(fields[8])?,
            stalls: fields[10].parse().ok()?,
            compiles: fields[11].parse().ok()?,
            misses: fields[12].parse().ok()?,
        })
    }
}

fn peak_cost(report: &serde_json::Value, song: &str, sample: &Sample) -> Option<f64> {
    let metrics = &report["metrics"];
    let peak = &metrics["peaks"][0];
    if report["row"] != sample.row
        || report["screen"] != "coop_endgame_screen"
        || metrics["song"] != song
        || metrics["frames"] != sample.frames
        || (peak["interval_ms"].as_f64()? - sample.worst_ms).abs() > 0.0051
    {
        return None;
    }
    let ms = peak["create_pso_ms"].as_f64()?;
    (ms.is_finite() && ms >= 0.).then_some((ms * 100.).round() / 100.)
}

fn read_cost(root: &Path, song: &str, sample: &Sample) -> Option<f64> {
    let file = fs::read(root.join(format!("row-{:03}.json", sample.row))).ok()?;
    peak_cost(&serde_json::from_slice(&file).ok()?, song, sample)
}

fn samples(csv: &str) -> BTreeMap<&str, Sample> {
    let mut by_song = BTreeMap::new();
    for row in csv.lines().skip(1) {
        let fields = row.split(',').collect::<Vec<_>>();
        let Some(&name) = fields.get(1).filter(|name| !name.is_empty()) else {
            continue;
        };
        if let Some(sample) = Sample::parse(&fields) {
            by_song
                .entry(name)
                .and_modify(|entry| *entry = None)
                .or_insert(Some(sample));
        }
    }
    by_song
        .into_iter()
        .filter_map(|(name, sample)| Some((name, sample?)))
        .collect()
}

fn cell<T: PartialOrd + std::fmt::Display>(row: &mut String, before: T, after: T) {
    let class = if after < before {
        "better"
    } else if after > before {
        "worse"
    } else {
        "same"
    };
    let _ = write!(row, "<td class='{class}'>{before} → {after}</td>");
}

pub(super) fn render(baseline: &str, current: &str, roots: (&Path, &Path)) -> String {
    let previous = samples(baseline);
    let mut rows = String::new();
    let mut count = 0;
    let mut totals = [0_u128; 4];
    for (name, new) in samples(current) {
        let Some(old) = previous.get(name) else {
            continue;
        };
        count += 1;
        for (total, value) in totals
            .iter_mut()
            .zip([old.stalls, new.stalls, old.misses, new.misses])
        {
            *total += u128::from(value);
        }
        let _ = write!(rows, "<tr><td>{}</td>", super::escape(name));
        cell(&mut rows, old.p99_ms, new.p99_ms);
        cell(&mut rows, old.worst_ms, new.worst_ms);
        if let (Some(before), Some(after)) = (
            read_cost(roots.0, name, old),
            read_cost(roots.1, name, &new),
        ) {
            cell(&mut rows, before, after);
        } else {
            rows.push_str("<td>—</td>");
        }
        cell(&mut rows, old.stalls, new.stalls);
        cell(&mut rows, old.compiles, new.compiles);
        cell(&mut rows, old.misses, new.misses);
        rows.push_str("</tr>");
    }
    let [old_stalls, stalls, old_misses, misses] = totals;
    format!(
        "<h2>Baseline → current · {count} matched songs</h2>
    <p>Only songs completed once in both runs. PSO time measures creation in each run’s worst frame.
    Vulkan counts new pipeline variants. A DirectX cache miss can still reuse a prewarmed pipeline.</p>
    <section><strong>{old_stalls} → {stalls}</strong> frames over 100 ms &nbsp; · &nbsp;
    <strong>{old_misses} → {misses}</strong> live cache misses</section>
    <div><table><thead><tr><th>Song</th><th>P99 (ms)</th><th>Worst (ms)</th>
    <th>PSO at worst (ms)</th><th>&gt;100 ms</th><th>Compiles</th><th>Live misses</th></tr></thead>
    <tbody>{rows}</tbody></table></div>"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(old: &str, new: &str) -> String {
        super::render(
            old,
            new,
            (Path::new("missing-old"), Path::new("missing-new")),
        )
    }

    #[test]
    fn distinguishes_reuse_from_missing_or_stale_peak_measurements() {
        let csv = "header\n1,s,complete,1,2,60,10,17,150,1,1,0,50\n";
        let samples = samples(csv);
        let sample = &samples["s"];
        let mut report = serde_json::json!({"row":1, "screen":"coop_endgame_screen",
            "metrics":{"song":"s","frames":2,"peaks":[{"interval_ms":150.004,"create_pso_ms":0.0}]}});
        assert_eq!(peak_cost(&report, "s", sample), Some(0.0));
        assert_eq!(peak_cost(&report, "other", sample), None);
        report["metrics"]["peaks"][0]["interval_ms"] = 140.into();
        assert_eq!(peak_cost(&report, "s", sample), None);
    }

    #[test]
    fn pairs_by_symbol_even_when_catalog_rows_move() {
        let old = "header\n1,<song>,complete,1,2,60,10,17,150,1,1,0,50\n";
        let new = "header\n1,other,complete,1,2,60,10,17,150,1,1,0,50\n2,<song>,complete,1,2,60,10,18,72,1,0,0,2\n";
        let html = render(old, new);
        assert!(html.contains("&lt;song&gt;"));
        assert!(html.contains("class='better'>50 → 2"));
        assert!(html.contains("class='worse'>17 → 18"));
        assert!(html.contains("class='same'>0 → 0"));
        assert!(!html.contains("other"));
    }

    #[test]
    fn ignores_incomplete_ambiguous_and_invalid_pairs() {
        let csv = "header\n1,s,complete,1,2,60,10,17,150,1,1,0,50\n";
        for invalid in [
            csv.repeat(2),
            csv.replace("complete", "failed"),
            csv.replace("150", "NaN"),
            csv.replace("17", "-1"),
            String::from("header\n1,s"),
        ] {
            assert!(render(csv, &invalid).contains("0 matched songs"));
            assert!(render(&invalid, csv).contains("0 matched songs"));
        }
    }
}
