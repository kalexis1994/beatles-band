//! The chart and numbers are painted into an independent premultiplied layer.
use super::{Snapshot, chart, resources::Resources, settings::Mode};
use resvg::{tiny_skia, usvg};
use std::fmt::Write;

const CREAM: &str = "#fff1ce";
const GOLD: &str = "#ffcb50";
const MINT: &str = "#72e2ca";
const LILAC: &str = "#bbbedc";

fn text(svg: &mut String, x: i32, y: i32, size: i32, color: &str, value: &str) {
    let value = value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    let _ = write!(
        svg,
        r#"<text x="{x}" y="{y}" fill="{color}" font-size="{size}">{value}</text>"#
    );
}

fn flower(svg: &mut String) {
    svg.push_str(r#"<g transform="translate(302 25) rotate(18)">"#);
    for step in 0..8 {
        let _ = write!(
            svg,
            r##"<ellipse cy="-10" rx="4.4" ry="8.3" fill="#fff0c1" transform="rotate({})"/>"##,
            step * 45
        );
    }
    svg.push_str(r##"<circle r="6" fill="#ffb62e"/><circle r="3" fill="#d24927"/></g>"##);
}

fn details(svg: &mut String, view: &Snapshot, resources: Resources) {
    let labels = &view.labels;
    let average = &view.stats.average;
    let percent = |v: Option<f64>| v.map_or_else(|| "—".into(), |p| format!("{p:.0}%"));
    let gib = |v: Option<u64>| {
        v.map_or_else(
            || "—".into(),
            |b| format!("{:.2} GiB", b as f64 / 1073741824.),
        )
    };
    let rows: [(&str, String); 8] = [
        (&labels.pc_gpu_wait, format!("{:.2} ms", average.wait_ms)),
        (&labels.pc_draw_calls, average.draws.to_string()),
        (&labels.pc_process_cpu, percent(resources.game)),
        (&labels.pc_system_cpu, percent(resources.system)),
        ("RAM", gib(resources.ram.map(|v| v as u64))),
        (
            "VRAM",
            gib((view.video_bytes > 0).then_some(view.video_bytes)),
        ),
        ("D3D12 · PSO", view.pipelines.to_string()),
        (
            "V-SYNC",
            if view.vsync {
                labels.pc_perf_on.to_string()
            } else {
                labels.pc_perf_off.to_string()
            },
        ),
    ];
    for (i, (name, value)) in rows.iter().enumerate() {
        let x = 20 + (i as i32 % 2) * 158;
        let y = 187 + (i as i32 / 2) * 40;
        text(svg, x, y, 11, LILAC, name);
        text(svg, x, y + 20, 18, CREAM, value);
    }
    let [w, h] = view.output;
    text(
        svg,
        20,
        363,
        12,
        GOLD,
        &format!("{w} × {h}   ·   {}", if view.hdr { "HDR" } else { "SDR" }),
    );
    text(
        svg,
        248,
        363,
        12,
        LILAC,
        &format!("v{}", env!("CARGO_PKG_VERSION")),
    );
}

fn artwork(
    view: &Snapshot,
    resources: Resources,
    width: u32,
    height: u32,
    logical_height: u32,
) -> String {
    let full = view.settings.mode == Mode::Full;
    let opacity = view.settings.opacity_percent.clamp(40, 100) as f32 / 100.;
    let (top, plot_height) = if full { (102., 47.) } else { (86., 31.) };
    let bottom = top + plot_height;
    let mut svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" viewBox="0 0 344 {logical_height}" preserveAspectRatio="none">
    <defs>
      <linearGradient id="night" x2=".92" y2=".65"><stop stop-color="#273464"/><stop offset="1" stop-color="#10132e"/></linearGradient>
      <linearGradient id="wash" x2="0" y2="1"><stop stop-color="#59cecb" stop-opacity=".34"/><stop offset="1" stop-color="#59cecb" stop-opacity=".03"/></linearGradient>
      <linearGradient id="heat" gradientUnits="userSpaceOnUse" x1="0" x2="0" y1="{top}" y2="{bottom}"><stop stop-color="#ff714c"/><stop offset=".36" stop-color="#ffd04f"/><stop offset=".56" stop-color="#72e2ca"/></linearGradient>
      <clipPath id="card"><rect x="1" y="1" width="342" height="{}" rx="20"/></clipPath>
    </defs>
    <g clip-path="url(#card)">
      <rect width="344" height="{logical_height}" fill="url(#night)" fill-opacity="{opacity}"/>
      <g transform="translate(0 -9)">
        <path d="M158 0 Q242 40 310 21 T366 55" fill="none" stroke="#be3039" stroke-width="15"/>
        <path d="M178 0 Q241 38 305 24 T366 56" fill="none" stroke="#ed702c" stroke-width="10"/>
        <path d="M181 0 Q246 46 304 29 T366 59" fill="none" stroke="#ffbd31" stroke-width="5"/>
      </g>
      <path fill="#ffeabc" d="M276 29q0 6 6 6q-6 0-6 6q0-6-6-6q6 0 6-6M147 12q0 4 4 4q-4 0-4 4q0-4-4-4q4 0 4-4"/>
      <g font-family="Arial" font-weight="bold">"##,
        logical_height - 2
    );
    flower(&mut svg);
    text(&mut svg, 20, 25, 13, GOLD, "THE BEATLE BAND");
    let s = &view.stats;
    let fps = if s.fps < 100. {
        format!("{:.1}", s.fps)
    } else {
        format!("{:.0}", s.fps.min(999.))
    };
    text(&mut svg, 17, 76, 52, CREAM, &fps);
    text(&mut svg, 132, 74, 15, GOLD, "FPS");
    text(
        &mut svg,
        188,
        55,
        17,
        CREAM,
        &format!("{:.2} ms", s.average.ms),
    );
    text(&mut svg, 188, 75, 12, LILAC, &view.labels.pc_frame_low);
    text(&mut svg, 274, 75, 14, MINT, &format!("{:.1}", s.low));
    if full {
        text(&mut svg, 20, 97, 10, LILAC, &view.labels.pc_frame_time);
        text(
            &mut svg,
            202,
            97,
            11,
            GOLD,
            &format!("{}  {:.1} ms", view.labels.pc_frame_peak, s.peak),
        );
    }
    chart::draw(&mut svg, &s.times, top, plot_height);
    if full {
        svg.push_str(r##"<path d="M20 166H324M20 341H324" stroke="#fff1cc" stroke-opacity=".22" stroke-width="1.3"/>"##);
        details(&mut svg, view, resources);
    } else {
        text(
            &mut svg,
            20,
            135,
            10,
            LILAC,
            &format!("v{}", env!("CARGO_PKG_VERSION")),
        );
        text(
            &mut svg,
            224,
            135,
            10,
            GOLD,
            &format!("{}  {:.1} ms", view.labels.pc_frame_peak, s.peak),
        );
    }
    svg.push_str(r##"</g></g></svg>"##);
    svg
}

pub(super) fn paint(
    view: &Snapshot,
    resources: Resources,
    fonts: &usvg::Options<'_>,
) -> Option<tiny_skia::Pixmap> {
    let height = if view.settings.mode == Mode::Full {
        379
    } else {
        146
    };
    let [w, h] = view.output;
    let scale = (view.settings.scale_percent.clamp(75, 200) as f32 / 100. * h as f32 / 1080.)
        .min(w as f32 / 360.)
        .min(h as f32 / (height + 24) as f32);
    let width = (344. * scale).round() as u32;
    let rows = (height as f32 * scale).round() as u32;
    let source = artwork(view, resources, width, rows, height);
    let tree = usvg::Tree::from_str(&source, fonts).ok()?;
    let mut pixmap = tiny_skia::Pixmap::new(width, rows)?;
    resvg::render(
        &tree,
        tiny_skia::Transform::identity(),
        &mut pixmap.as_mut(),
    );
    Some(pixmap)
}

#[cfg(test)]
mod tests;
