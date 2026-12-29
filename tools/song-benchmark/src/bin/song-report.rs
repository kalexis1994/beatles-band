//! Render a self-contained local report while the serial benchmark holds its lock.
#[path = "report/comparison.rs"]
mod comparison;
use std::{env, fmt::Write as _, fs, io, path::Path, thread, time::Duration};

fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn page(
    root: &Path,
    running: bool,
    baseline: Option<&(std::path::PathBuf, String)>,
) -> io::Result<String> {
    let catalog: serde_json::Value = serde_json::from_slice(&fs::read(root.join("catalog.json"))?)?;
    let count = catalog[0]
        .as_array()
        .ok_or_else(|| io::Error::other("Invalid catalog"))?
        .len();
    let current = fs::read_to_string(root.join("active.txt"))?;
    let current = current.trim();
    let progress = if current.starts_with("row-")
        && current
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-')
    {
        fs::read_to_string(root.join(current).join("progress.txt"))
            .unwrap_or_else(|_| "Preparing isolated session".into())
    } else {
        String::new()
    };
    let csv = fs::read_to_string(root.join("summary.csv"))?;
    let mut rows = csv
        .lines()
        .skip(1)
        .map(|row| row.split(',').collect::<Vec<_>>())
        .filter(|fields| fields.len() == 13 && fields[0].parse::<u32>().is_ok())
        .collect::<Vec<_>>();
    let ok = rows.iter().filter(|r| r[2] == "complete").count();
    let peak = |row: &Vec<&str>| row[8].parse::<f64>().unwrap_or_default();
    rows.sort_by(|a, b| peak(b).total_cmp(&peak(a)));
    let mut table = String::new();
    for row in &rows {
        let index = row[0].parse::<u32>().map_err(io::Error::other)?;
        let name = if row[1].is_empty() {
            format!("Row {index}")
        } else {
            escape(row[1])
        };
        let class = if row[2] != "complete" {
            "failed"
        } else if peak(row) > 100. {
            "slow"
        } else {
            "ok"
        };
        let _ = write!(
            table,
            "<tr class='{class}'><td><a href='row-{index:03}.json'>{name}</a></td>"
        );
        for field in [2, 5, 6, 7, 8, 9, 10, 11, 12] {
            let _ = write!(table, "<td>{}</td>", escape(row[field]));
        }
        table.push_str("</tr>");
    }
    if rows.is_empty() {
        table.push_str("<tr><td colspan='10'>Waiting for the first result screen…</td></tr>");
    }
    Ok(include_str!("report.html")
        .replace(
            "@refresh@",
            if running {
                "<meta http-equiv='refresh' content='10'>"
            } else {
                ""
            },
        )
        .replace("@state@", if running { "Running" } else { "Stopped" })
        .replace("@passed@", &ok.to_string())
        .replace("@failed@", &(rows.len() - ok).to_string())
        .replace("@attempted@", &rows.len().to_string())
        .replace("@total@", &count.to_string())
        .replace(
            "@comparison@",
            &baseline
                .map(|(path, csv_before)| comparison::render(csv_before, &csv, (path, root)))
                .unwrap_or_default(),
        )
        .replace("@table@", &table)
        .replace("@current@", &escape(current))
        .replace("@progress@", &escape(&progress)))
}

fn main() -> io::Result<()> {
    let mut args = env::args_os().skip(1);
    let usage = || io::Error::other("Usage: song-report OUTPUT [BASELINE]");
    let root = args.next().ok_or_else(usage)?;
    let baseline = args
        .next()
        .map(|path| {
            fs::read_to_string(Path::new(&path).join("summary.csv")).map(|csv| (path.into(), csv))
        })
        .transpose()?;
    if args.next().is_some() {
        return Err(usage());
    }
    let root = Path::new(&root);
    let file = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(root.join("suite.lock"))?;
    loop {
        let running = match file.try_lock() {
            Err(std::fs::TryLockError::WouldBlock) => true,
            Err(std::fs::TryLockError::Error(error)) => return Err(error),
            Ok(()) => {
                file.unlock()?;
                false
            }
        };
        let result = page(root, running, baseline.as_ref()).and_then(|html| {
            let path = root.join("report.pending");
            fs::write(&path, html)?;
            fs::rename(path, root.join("report.html"))
        });
        if !running {
            return result;
        }
        if let Err(error) = result {
            eprintln!("{error}");
        }
        thread::sleep(Duration::from_secs(10));
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn local_records_are_plain_text() {
        assert_eq!(super::escape("<b>&"), "&lt;b&gt;&amp;");
    }
}
