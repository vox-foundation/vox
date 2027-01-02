//! Pure `std.plot` chart plans. Building a plan stores frame, chart kind, labels, and does not
//! call the Python worker.

use std::sync::atomic::{AtomicU32, Ordering};

use crate::eval::frame_plan::FramePlan;

static PLOT_WORKER_CALLS: AtomicU32 = AtomicU32::new(0);

#[must_use]
pub fn plot_worker_calls() -> u32 {
    PLOT_WORKER_CALLS.load(Ordering::SeqCst)
}

/// Pure `std.plot` figure specification rendered inside the Python worker on `.save(png)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlotPlan {
    chart_kind: &'static str,
    frame: FramePlan,
    x_col: Option<String>,
    y_col: Option<String>,
    title_text: Option<String>,
    legend_enabled: Option<bool>,
    worker_calls: u32,
}

impl PlotPlan {
    fn new(chart_kind: &'static str, frame: FramePlan) -> Self {
        Self {
            chart_kind,
            frame,
            x_col: None,
            y_col: None,
            title_text: None,
            legend_enabled: None,
            worker_calls: plot_worker_calls(),
        }
    }

    #[must_use]
    pub fn line(frame: FramePlan) -> Self {
        Self::new("line", frame)
    }

    #[must_use]
    pub fn scatter(frame: FramePlan) -> Self {
        Self::new("scatter", frame)
    }

    #[must_use]
    pub fn bar(frame: FramePlan) -> Self {
        Self::new("bar", frame)
    }

    #[must_use]
    pub fn hist(frame: FramePlan) -> Self {
        Self::new("hist", frame)
    }

    #[must_use]
    pub fn x(&self, col: &str) -> Self {
        let mut next = self.clone();
        next.x_col = Some(col.to_string());
        next
    }

    #[must_use]
    pub fn y(&self, col: &str) -> Self {
        let mut next = self.clone();
        next.y_col = Some(col.to_string());
        next
    }

    #[must_use]
    pub fn title(&self, text: &str) -> Self {
        let mut next = self.clone();
        next.title_text = Some(text.to_string());
        next
    }

    #[must_use]
    pub fn legend(&self, enabled: bool) -> Self {
        let mut next = self.clone();
        next.legend_enabled = Some(enabled);
        next
    }

    #[must_use]
    pub fn chart_kind(&self) -> &'static str {
        self.chart_kind
    }

    #[must_use]
    pub fn frame(&self) -> &FramePlan {
        &self.frame
    }

    #[must_use]
    pub fn x_col(&self) -> Option<&str> {
        self.x_col.as_deref()
    }

    #[must_use]
    pub fn y_col(&self) -> Option<&str> {
        self.y_col.as_deref()
    }

    #[must_use]
    pub fn title_text(&self) -> Option<&str> {
        self.title_text.as_deref()
    }

    #[must_use]
    pub fn legend_enabled(&self) -> Option<bool> {
        self.legend_enabled
    }

    #[must_use]
    pub fn worker_calls(&self) -> u32 {
        self.worker_calls
    }

    /// Render a deterministic, accessible, XML-escaped SVG representation of this chart plan
    /// without invoking the Python worker.
    ///
    /// When `self.frame.path()` exists on disk as a readable CSV with numeric series data,
    /// applies the recorded [`FramePlan`] steps (`filter`, `group_by` + `agg`, `sort`) in pure
    /// Rust and scales the actual values into the SVG viewport (`data-mode="data"`). When the
    /// source CSV is virtual or not yet materialized on disk, emits a deterministic preview
    /// explicitly marked `data-mode="skeleton"`.
    pub fn to_svg(&self) -> Result<String, String> {
        let candidate = std::path::Path::new(self.frame.path());
        let resolved = candidate.is_file().then_some(candidate);
        self.to_svg_with_path(resolved)
    }

    pub(crate) fn to_svg_with_path(
        &self,
        resolved_csv: Option<&std::path::Path>,
    ) -> Result<String, String> {
        if !matches!(self.chart_kind, "line" | "scatter" | "bar" | "hist") {
            return Err(format!(
                "unsupported chart kind for SVG rendering: `{}`",
                self.chart_kind
            ));
        }

        let data_series = resolved_csv.and_then(|p| self.extract_csv_series(p));
        let (mode, series_markup) = match data_series {
            Some((xs, ys)) if !ys.is_empty() => {
                ("data", render_data_series(self.chart_kind, &xs, &ys))
            }
            _ => (
                "skeleton",
                render_skeleton_series(self.chart_kind).to_string(),
            ),
        };

        let raw_title = self
            .title_text
            .as_deref()
            .filter(|t| !t.trim().is_empty())
            .unwrap_or(self.chart_kind);
        let escaped_title = xml_escape(raw_title);
        let escaped_source = xml_escape(self.frame.path());
        let escaped_x = self.x_col.as_deref().map(xml_escape);
        let escaped_y = self.y_col.as_deref().map(xml_escape);
        let mode_suffix = if mode == "skeleton" {
            " (skeleton preview: source CSV not materialized on disk)"
        } else {
            ""
        };
        let desc_text = match (&escaped_x, &escaped_y) {
            (Some(x), Some(y)) => format!(
                "{} chart of {y} versus {x} from {escaped_source}{mode_suffix}",
                self.chart_kind
            ),
            (Some(x), None) => format!(
                "{} chart of {x} from {escaped_source}{mode_suffix}",
                self.chart_kind
            ),
            (None, Some(y)) => format!(
                "{} chart of {y} from {escaped_source}{mode_suffix}",
                self.chart_kind
            ),
            (None, None) => format!(
                "{} chart from {escaped_source}{mode_suffix}",
                self.chart_kind
            ),
        };

        let mut svg = String::with_capacity(1024);
        svg.push_str("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 640 360\" width=\"640\" height=\"360\" role=\"img\" aria-label=\"");
        svg.push_str(&escaped_title);
        svg.push_str("\" data-chart=\"");
        svg.push_str(self.chart_kind);
        svg.push_str("\" data-mode=\"");
        svg.push_str(mode);
        svg.push_str("\" data-source=\"");
        svg.push_str(&escaped_source);
        svg.push_str("\">\n");
        svg.push_str("  <title>");
        svg.push_str(&escaped_title);
        svg.push_str("</title>\n");
        svg.push_str("  <desc>");
        svg.push_str(&desc_text);
        svg.push_str("</desc>\n");
        svg.push_str("  <rect x=\"0\" y=\"0\" width=\"640\" height=\"360\" fill=\"#ffffff\"/>\n");
        if self.title_text.is_some() {
            svg.push_str("  <text x=\"320\" y=\"32\" text-anchor=\"middle\" font-family=\"sans-serif\" font-size=\"16\" font-weight=\"600\" fill=\"#0f172a\">");
            svg.push_str(&escaped_title);
            svg.push_str("</text>\n");
        }
        svg.push_str("  <g class=\"vox-plot-axes\" stroke=\"#94a3b8\" stroke-width=\"1\">\n");
        svg.push_str("    <line x1=\"64\" y1=\"52\" x2=\"64\" y2=\"300\"/>\n");
        svg.push_str("    <line x1=\"64\" y1=\"300\" x2=\"600\" y2=\"300\"/>\n");
        svg.push_str("  </g>\n");
        if let Some(x_label) = &escaped_x {
            svg.push_str("  <text x=\"332\" y=\"340\" text-anchor=\"middle\" font-family=\"sans-serif\" font-size=\"12\" fill=\"#334155\">");
            svg.push_str(x_label);
            svg.push_str("</text>\n");
        }
        if let Some(y_label) = &escaped_y {
            svg.push_str("  <text x=\"22\" y=\"176\" text-anchor=\"middle\" font-family=\"sans-serif\" font-size=\"12\" fill=\"#334155\" transform=\"rotate(-90 22 176)\">");
            svg.push_str(y_label);
            svg.push_str("</text>\n");
        }
        svg.push_str("  <g class=\"vox-plot-series\" data-chart=\"");
        svg.push_str(self.chart_kind);
        svg.push_str("\">\n");
        svg.push_str(&series_markup);
        svg.push_str("  </g>\n");
        if self.legend_enabled != Some(false) {
            let legend_label = escaped_y
                .as_deref()
                .or(escaped_x.as_deref())
                .unwrap_or(self.chart_kind);
            svg.push_str("  <g class=\"vox-plot-legend\">\n");
            svg.push_str(
                "    <rect x=\"488\" y=\"58\" width=\"10\" height=\"10\" fill=\"#2563eb\"/>\n",
            );
            svg.push_str("    <text x=\"504\" y=\"67\" font-family=\"sans-serif\" font-size=\"11\" fill=\"#334155\">");
            svg.push_str(legend_label);
            svg.push_str("</text>\n");
            svg.push_str("  </g>\n");
        }
        svg.push_str("</svg>\n");
        Ok(svg)
    }

    fn extract_csv_series(&self, csv_path: &std::path::Path) -> Option<(Vec<f64>, Vec<f64>)> {
        use std::io::Read;
        const MAX_CSV_BYTES: u64 = 16 * 1024 * 1024;
        let meta = std::fs::metadata(csv_path).ok()?;
        if !meta.is_file() || meta.len() > MAX_CSV_BYTES {
            return None;
        }
        let file = std::fs::File::open(csv_path).ok()?;
        let mut raw = String::new();
        file.take(MAX_CSV_BYTES).read_to_string(&mut raw).ok()?;
        let mut lines = raw.lines().map(str::trim).filter(|l| !l.is_empty());
        let mut headers = split_csv_line(lines.next()?);
        if headers.is_empty() {
            return None;
        }
        let mut rows: Vec<Vec<String>> = lines.map(split_csv_line).collect();
        if rows.is_empty() {
            return None;
        }

        // Apply recorded `filter(col("...").eq("..."))` if present.
        if let Some(fe) = self.frame.filter_expr()
            && fe.op() == "eq"
            && let (Some(col_name), Some(lit)) = (fe.child().and_then(|c| c.column()), fe.literal())
            && let Some(col_idx) = headers.iter().position(|h| h == col_name)
        {
            rows.retain(|r| r.get(col_idx).is_some_and(|v| v == lit));
        }

        // Apply `group_by` + `agg(col(...).sum())` if present.
        let group_keys = self.frame.group_keys();
        let agg_exprs = self.frame.agg_exprs();
        if !group_keys.is_empty() && !agg_exprs.is_empty() {
            let key_indices: Option<Vec<usize>> = group_keys
                .iter()
                .map(|k| headers.iter().position(|h| h == k))
                .collect();
            let agg_specs: Option<Vec<(usize, String)>> = agg_exprs
                .iter()
                .map(|ae| {
                    let src_col = ae
                        .child()
                        .and_then(|c| c.column())
                        .or_else(|| ae.column())?;
                    let idx = headers.iter().position(|h| h == src_col)?;
                    let out_name = ae.alias_name().unwrap_or(src_col).to_string();
                    Some((idx, out_name))
                })
                .collect();
            if let (Some(k_idxs), Some(a_specs)) = (key_indices, agg_specs) {
                let mut groups: Vec<(Vec<String>, Vec<f64>)> = Vec::new();
                for row in &rows {
                    let key_vals: Vec<String> = k_idxs
                        .iter()
                        .map(|&i| row.get(i).cloned().unwrap_or_default())
                        .collect();
                    let pos =
                        if let Some(existing) = groups.iter().position(|(k, _)| k == &key_vals) {
                            existing
                        } else {
                            groups.push((key_vals, vec![0.0; a_specs.len()]));
                            groups.len() - 1
                        };
                    for (agg_i, &(col_i, _)) in a_specs.iter().enumerate() {
                        if let Some(val) = row.get(col_i).and_then(|s| s.parse::<f64>().ok())
                            && val.is_finite()
                        {
                            groups[pos].1[agg_i] += val;
                        }
                    }
                }
                let mut next_headers = group_keys.to_vec();
                for (_, name) in &a_specs {
                    next_headers.push(name.clone());
                }
                let mut next_rows = Vec::with_capacity(groups.len());
                for (mut kvals, sums) in groups {
                    for s in sums {
                        kvals.push(format!("{s}"));
                    }
                    next_rows.push(kvals);
                }
                headers = next_headers;
                rows = next_rows;
            }
        }

        // Apply `sort` if present.
        if let Some(sort_col) = self.frame.sort_column()
            && let Some(s_idx) = headers.iter().position(|h| h == sort_col)
        {
            let nulls_first = self.frame.sort_nulls() == Some("first");
            rows.sort_by(|a, b| {
                let av = a.get(s_idx).map(String::as_str).unwrap_or("");
                let bv = b.get(s_idx).map(String::as_str).unwrap_or("");
                match (av.is_empty(), bv.is_empty()) {
                    (true, true) => std::cmp::Ordering::Equal,
                    (true, false) => {
                        if nulls_first {
                            std::cmp::Ordering::Less
                        } else {
                            std::cmp::Ordering::Greater
                        }
                    }
                    (false, true) => {
                        if nulls_first {
                            std::cmp::Ordering::Greater
                        } else {
                            std::cmp::Ordering::Less
                        }
                    }
                    (false, false) => match (av.parse::<f64>(), bv.parse::<f64>()) {
                        (Ok(af), Ok(bf)) => af.total_cmp(&bf),
                        _ => av.cmp(bv),
                    },
                }
            });
        }

        if rows.is_empty() {
            return None;
        }

        let y_target = if self.chart_kind == "hist" {
            self.y_col.as_deref().or(self.x_col.as_deref())
        } else {
            self.y_col.as_deref()
        };
        let y_idx = y_target
            .and_then(|yc| headers.iter().position(|h| h == yc))
            .or_else(|| {
                (0..headers.len()).rev().find(|&ci| {
                    rows.iter()
                        .any(|r| r.get(ci).and_then(|s| s.parse::<f64>().ok()).is_some())
                })
            })?;
        let x_idx = self
            .x_col
            .as_deref()
            .and_then(|xc| headers.iter().position(|h| h == xc))
            .or_else(|| (headers.len() >= 2 && y_idx != 0).then_some(0));

        let mut xs = Vec::with_capacity(rows.len());
        let mut ys = Vec::with_capacity(rows.len());
        for (row_idx, row) in rows.iter().enumerate() {
            let Some(yv) = row
                .get(y_idx)
                .and_then(|s| s.parse::<f64>().ok())
                .filter(|v| v.is_finite())
            else {
                continue;
            };
            let xv = x_idx
                .and_then(|xi| row.get(xi))
                .and_then(|s| s.parse::<f64>().ok())
                .filter(|v| v.is_finite())
                .unwrap_or(row_idx as f64);
            xs.push(xv);
            ys.push(yv);
        }
        (!ys.is_empty()).then_some((xs, ys))
    }
}

fn split_csv_line(line: &str) -> Vec<String> {
    let mut fields = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut chars = line.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '"' => {
                if in_quotes && chars.peek() == Some(&'"') {
                    cur.push('"');
                    let _ = chars.next();
                } else {
                    in_quotes = !in_quotes;
                }
            }
            ',' if !in_quotes => {
                fields.push(cur.trim().to_string());
                cur.clear();
            }
            _ => cur.push(ch),
        }
    }
    fields.push(cur.trim().to_string());
    fields
}

fn render_skeleton_series(chart_kind: &str) -> &'static str {
    match chart_kind {
        "line" => concat!(
            "    <polyline fill=\"none\" stroke=\"#2563eb\" stroke-width=\"2\" ",
            "points=\"80,260 200,210 320,170 440,120 560,90\"/>\n"
        ),
        "scatter" => concat!(
            "    <circle cx=\"110\" cy=\"250\" r=\"4\" fill=\"#2563eb\"/>\n",
            "    <circle cx=\"220\" cy=\"195\" r=\"4\" fill=\"#2563eb\"/>\n",
            "    <circle cx=\"335\" cy=\"160\" r=\"4\" fill=\"#2563eb\"/>\n",
            "    <circle cx=\"450\" cy=\"115\" r=\"4\" fill=\"#2563eb\"/>\n",
            "    <circle cx=\"545\" cy=\"95\" r=\"4\" fill=\"#2563eb\"/>\n"
        ),
        "bar" => concat!(
            "    <rect x=\"100\" y=\"190\" width=\"72\" height=\"110\" fill=\"#2563eb\"/>\n",
            "    <rect x=\"215\" y=\"140\" width=\"72\" height=\"160\" fill=\"#2563eb\"/>\n",
            "    <rect x=\"330\" y=\"110\" width=\"72\" height=\"190\" fill=\"#2563eb\"/>\n",
            "    <rect x=\"445\" y=\"160\" width=\"72\" height=\"140\" fill=\"#2563eb\"/>\n"
        ),
        "hist" => concat!(
            "    <rect x=\"80\" y=\"230\" width=\"96\" height=\"70\" fill=\"#0d9488\" stroke=\"#ffffff\" stroke-width=\"1\"/>\n",
            "    <rect x=\"176\" y=\"160\" width=\"96\" height=\"140\" fill=\"#0d9488\" stroke=\"#ffffff\" stroke-width=\"1\"/>\n",
            "    <rect x=\"272\" y=\"110\" width=\"96\" height=\"190\" fill=\"#0d9488\" stroke=\"#ffffff\" stroke-width=\"1\"/>\n",
            "    <rect x=\"368\" y=\"145\" width=\"96\" height=\"155\" fill=\"#0d9488\" stroke=\"#ffffff\" stroke-width=\"1\"/>\n",
            "    <rect x=\"464\" y=\"215\" width=\"96\" height=\"85\" fill=\"#0d9488\" stroke=\"#ffffff\" stroke-width=\"1\"/>\n"
        ),
        _ => "",
    }
}

fn render_data_series(chart_kind: &str, xs: &[f64], ys: &[f64]) -> String {
    const X_LEFT: f64 = 80.0;
    const X_WIDTH: f64 = 480.0;
    const Y_TOP: f64 = 72.0;
    const Y_BOTTOM: f64 = 290.0;
    const AXIS_BOTTOM: f64 = 300.0;

    let mut out = String::new();
    if chart_kind == "hist" {
        let bins = 5usize;
        let min_v = ys.iter().copied().fold(f64::INFINITY, f64::min);
        let max_v = ys.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let span = (max_v - min_v).abs();
        let mut counts = [0usize; 5];
        if span < 1e-12 {
            counts[bins / 2] = ys.len();
        } else {
            for &v in ys {
                let ratio = ((v - min_v) / span).clamp(0.0, 1.0);
                let idx = ((ratio * bins as f64).floor() as usize).min(bins - 1);
                counts[idx] += 1;
            }
        }
        let max_count = (*counts.iter().max().unwrap_or(&1)).max(1) as f64;
        let bin_w = X_WIDTH / bins as f64;
        for (i, &c) in counts.iter().enumerate() {
            let h = ((c as f64 / max_count) * (AXIS_BOTTOM - Y_TOP)).max(2.0);
            let x = X_LEFT + (i as f64) * bin_w;
            let y = AXIS_BOTTOM - h;
            out.push_str(&format!(
                "    <rect x=\"{x:.1}\" y=\"{y:.1}\" width=\"{bin_w:.1}\" height=\"{h:.1}\" fill=\"#0d9488\" stroke=\"#ffffff\" stroke-width=\"1\"/>\n"
            ));
        }
        return out;
    }

    if chart_kind == "bar" {
        let max_y = ys.iter().copied().fold(0.0_f64, f64::max).max(1e-9);
        let n = ys.len().max(1);
        let slot_w = X_WIDTH / n as f64;
        let bar_w = (slot_w * 0.7).clamp(6.0, 96.0);
        for (i, &yv) in ys.iter().enumerate() {
            let clamped = yv.max(0.0);
            let h = ((clamped / max_y) * (AXIS_BOTTOM - Y_TOP)).max(2.0);
            let x = X_LEFT + (i as f64) * slot_w + (slot_w - bar_w) * 0.5;
            let y = AXIS_BOTTOM - h;
            out.push_str(&format!(
                "    <rect x=\"{x:.1}\" y=\"{y:.1}\" width=\"{bar_w:.1}\" height=\"{h:.1}\" fill=\"#2563eb\"/>\n"
            ));
        }
        return out;
    }

    let x_min = xs.iter().copied().fold(f64::INFINITY, f64::min);
    let x_max = xs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let x_span = (x_max - x_min).abs();
    let y_min = ys.iter().copied().fold(f64::INFINITY, f64::min);
    let y_max = ys.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let y_span = (y_max - y_min).abs();

    let map_point = |idx: usize, xv: f64, yv: f64| -> (f64, f64) {
        let nx = if xs.len() <= 1 {
            0.5
        } else if x_span < 1e-12 {
            idx as f64 / (xs.len() - 1) as f64
        } else {
            ((xv - x_min) / x_span).clamp(0.0, 1.0)
        };
        let ny = if y_span < 1e-12 {
            0.5
        } else {
            ((yv - y_min) / y_span).clamp(0.0, 1.0)
        };
        let px = X_LEFT + nx * X_WIDTH;
        let py = Y_BOTTOM - ny * (Y_BOTTOM - Y_TOP);
        (px, py)
    };

    if chart_kind == "scatter" {
        for (i, (&xv, &yv)) in xs.iter().zip(ys.iter()).enumerate() {
            let (px, py) = map_point(i, xv, yv);
            out.push_str(&format!(
                "    <circle cx=\"{px:.1}\" cy=\"{py:.1}\" r=\"4\" fill=\"#2563eb\"/>\n"
            ));
        }
    } else {
        let mut pts = Vec::with_capacity(ys.len().max(2));
        for (i, (&xv, &yv)) in xs.iter().zip(ys.iter()).enumerate() {
            let (px, py) = map_point(i, xv, yv);
            pts.push(format!("{px:.1},{py:.1}"));
        }
        if pts.len() == 1 {
            pts.push(pts[0].clone());
        }
        out.push_str(&format!(
            "    <polyline fill=\"none\" stroke=\"#2563eb\" stroke-width=\"2\" points=\"{}\"/>\n",
            pts.join(" ")
        ));
    }
    out
}

fn xml_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            other => out.push(other),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{PlotPlan, plot_worker_calls};
    use crate::eval::frame_plan::FramePlan;

    #[test]
    fn to_svg_renders_all_four_chart_kinds_deterministically_without_worker() {
        let before = plot_worker_calls();
        let frame = FramePlan::scan_csv("metrics/loss.csv");

        let line = PlotPlan::line(frame.clone())
            .title("Loss")
            .x("epoch")
            .y("loss")
            .to_svg()
            .expect("line svg");
        let line_repeat = PlotPlan::line(frame.clone())
            .title("Loss")
            .x("epoch")
            .y("loss")
            .to_svg()
            .expect("line svg repeat");
        assert_eq!(line, line_repeat, "SVG output must be deterministic");
        assert!(line.starts_with("<svg "));
        assert!(line.ends_with("</svg>\n"));
        assert!(line.contains("viewBox=\"0 0 640 360\""));
        assert!(line.contains("role=\"img\""));
        assert!(line.contains("<polyline "));
        assert!(line.contains("<title>Loss</title>"));

        let scatter = PlotPlan::scatter(frame.clone()).to_svg().expect("scatter");
        assert!(scatter.contains("<circle "));

        let bar = PlotPlan::bar(frame.clone())
            .legend(false)
            .to_svg()
            .expect("bar");
        assert!(bar.contains("data-chart=\"bar\""));
        assert!(!bar.contains("vox-plot-legend"));

        let hist = PlotPlan::hist(frame).legend(true).to_svg().expect("hist");
        assert!(hist.contains("data-chart=\"hist\""));
        assert!(hist.contains("vox-plot-legend"));
        assert_eq!(plot_worker_calls(), before);
    }

    #[test]
    fn to_svg_escapes_xml_special_characters() {
        let frame = FramePlan::scan_csv("data/a&b<1>.csv");
        let svg = PlotPlan::line(frame)
            .title("Loss <Train & Val> \"v1\" 'a'")
            .x("epoch<0>")
            .y("loss&err")
            .to_svg()
            .expect("escaped svg");

        assert!(svg.contains("Loss &lt;Train &amp; Val&gt; &quot;v1&quot; &#39;a&#39;"));
        assert!(svg.contains("epoch&lt;0&gt;"));
        assert!(svg.contains("loss&amp;err"));
        assert!(svg.contains("data-source=\"data/a&amp;b&lt;1&gt;.csv\""));
        assert!(svg.contains("data-mode=\"skeleton\""));
        assert!(!svg.contains("<Train"));
        assert!(!svg.contains("<0>"));
    }

    #[test]
    fn to_svg_drives_coordinates_from_real_csv_frame_data() {
        let dir = tempfile::tempdir().expect("tempdir");
        let csv_a = dir.path().join("run_a.csv");
        let csv_b = dir.path().join("run_b.csv");
        std::fs::write(&csv_a, "epoch,loss\n0,10.0\n1,5.0\n2,0.0\n").expect("write csv_a");
        std::fs::write(&csv_b, "epoch,loss\n0,0.0\n1,2.0\n2,10.0\n").expect("write csv_b");

        let svg_a = PlotPlan::line(FramePlan::scan_csv(&csv_a.to_string_lossy()))
            .x("epoch")
            .y("loss")
            .to_svg()
            .expect("svg_a");
        let svg_b = PlotPlan::line(FramePlan::scan_csv(&csv_b.to_string_lossy()))
            .x("epoch")
            .y("loss")
            .to_svg()
            .expect("svg_b");

        assert!(svg_a.contains("data-mode=\"data\""), "{svg_a}");
        assert!(svg_b.contains("data-mode=\"data\""), "{svg_b}");
        assert!(
            svg_a.contains("points=\"80.0,72.0 320.0,181.0 560.0,290.0\""),
            "descending loss should slope downward in SVG Y: {svg_a}"
        );
        assert!(
            svg_b.contains("points=\"80.0,290.0 320.0,246.4 560.0,72.0\""),
            "ascending loss should slope upward in SVG Y: {svg_b}"
        );
        assert_ne!(svg_a, svg_b);
    }
}
