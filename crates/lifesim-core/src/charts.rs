use crate::analytics::{ComparisonResult, MonteCarloResult, SensitivityResult};
use crate::ledger::{calc_monthly_rollup, Ledger};
use crate::palette::PALETTE;
use std::fmt::Write as _;

fn escape_xml(raw: &str) -> String {
    raw.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Convert internal snake_case account keys into readable chart titles.
pub fn humanize_account_label(raw: &str) -> String {
    raw.split('_')
        .filter(|p| !p.is_empty())
        .map(|part| match part {
            "hysa" => "HYSA".to_string(),
            "hsa" => "HSA".to_string(),
            "fsa" => "FSA".to_string(),
            "cd" => "CD".to_string(),
            "401k" => "401(k)".to_string(),
            "ira" => "IRA".to_string(),
            "roth" => "Roth".to_string(),
            "trad" | "traditional" => "Traditional".to_string(),
            other => {
                let mut ch = other.chars();
                match ch.next() {
                    Some(first) => format!("{}{}", first.to_uppercase(), ch.as_str()),
                    None => String::new(),
                }
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn format_compact_dollar(val: f64) -> String {
    let abs = val.abs();
    let sign = if val < 0.0 { "-" } else { "" };
    if abs >= 1_000_000.0 {
        format!("{sign}${:.1}M", abs / 1_000_000.0)
    } else if abs >= 1_000.0 {
        format!("{sign}${:.0}k", abs / 1_000.0)
    } else {
        format!("{sign}${abs:.0}")
    }
}

fn polyline_points(vals: &[f64], pad_l: f64, pad_t: f64, plot_w: f64, plot_h: f64, lo: f64, span: f64) -> String {
    if vals.is_empty() {
        return String::new();
    }
    let step = (vals.len() / 260).max(1);
    let mut idxs: Vec<usize> = (0..vals.len()).step_by(step).collect();
    if *idxs.last().unwrap_or(&0) != vals.len() - 1 {
        idxs.push(vals.len() - 1);
    }
    let denom = (vals.len() - 1).max(1) as f64;
    let mut out = String::new();
    for idx in idxs {
        let x = pad_l + (idx as f64 / denom) * plot_w;
        let y = pad_t + (1.0 - (vals[idx] - lo) / span) * plot_h;
        let _ = write!(out, "{x:.1},{y:.1} ");
    }
    out
}

fn svg_frame_start(w: f64, h: f64, title: &str, dark: bool) -> String {
    let bg = if dark { "#0f172a" } else { "#ffffff" };
    let fg = if dark { "#f8fafc" } else { "#0f172a" };
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {w} {h}\" width=\"{w}\" height=\"{h}\" font-family=\"Inter, system-ui, sans-serif\">\
        <rect width=\"{w}\" height=\"{h}\" fill=\"{bg}\"/>\
        <text x=\"{:.1}\" y=\"26\" text-anchor=\"middle\" font-size=\"15\" font-weight=\"600\" fill=\"{fg}\">{}</text>",
        w / 2.0,
        escape_xml(title)
    )
}

/// Render Net Worth & Liquid Net Worth SVG chart with goal milestones.
pub fn render_net_worth_svg(ledger: &Ledger, dark: bool) -> String {
    let recs = &ledger.daily_records;
    if recs.is_empty() {
        return String::new();
    }
    let (w, h, pad_l, pad_r, pad_t, pad_b) = (920.0, 420.0, 74.0, 24.0, 44.0, 44.0);
    let plot_w = w - pad_l - pad_r;
    let plot_h = h - pad_t - pad_b;
    let nw: Vec<f64> = recs.iter().map(|r| r.total_net_worth).collect();
    let liq: Vec<f64> = recs.iter().map(|r| r.liquid_net_worth).collect();
    let lo = nw.iter().chain(liq.iter()).copied().fold(f64::INFINITY, f64::min);
    let hi = nw.iter().chain(liq.iter()).copied().fold(f64::NEG_INFINITY, f64::max);
    let span = (hi - lo).max(1.0);
    let grid_col = if dark { "#334155" } else { "#e2e8f0" };
    let axis_col = if dark { "#94a3b8" } else { "#475569" };
    let line_nw = if dark { "#f8fafc" } else { "#0f172a" };

    let mut svg = svg_frame_start(w, h, "Net Worth Over Time", dark);
    for tick in 0..=4 {
        let frac = tick as f64 / 4.0;
        let y = pad_t + (1.0 - frac) * plot_h;
        let tick_dollars = lo + frac * span;
        let _ = write!(
            svg,
            "<line x1=\"{pad_l}\" y1=\"{y:.1}\" x2=\"{:.1}\" y2=\"{y:.1}\" stroke=\"{grid_col}\" stroke-dasharray=\"3,3\"/>\
            <text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"end\" font-size=\"11\" fill=\"{axis_col}\">{}</text>",
            pad_l + plot_w,
            pad_l - 8.0,
            y + 4.0,
            format_compact_dollar(tick_dollars)
        );
    }

    let denom_all = (recs.len() - 1).max(1) as f64;
    for goal in &ledger.goal_results {
        if !goal.achieved {
            continue;
        }
        if let Some(ad) = &goal.achieved_date {
            if let Some(idx) = recs.iter().position(|r| r.date.to_string() == *ad) {
                let gx = pad_l + (idx as f64 / denom_all) * plot_w;
                let _ = write!(
                    svg,
                    "<line x1=\"{gx:.1}\" y1=\"{pad_t}\" x2=\"{gx:.1}\" y2=\"{:.1}\" stroke=\"#16a34a\" stroke-dasharray=\"4,3\" stroke-width=\"1.3\"/>\
                    <text x=\"{:.1}\" y=\"{:.1}\" font-size=\"11\" fill=\"#16a34a\">{}</text>",
                    pad_t + plot_h,
                    gx + 4.0,
                    pad_t + 14.0,
                    escape_xml(&goal.name)
                );
            }
        }
    }

    let nw_pts = polyline_points(&nw, pad_l, pad_t, plot_w, plot_h, lo, span);
    let liq_pts = polyline_points(&liq, pad_l, pad_t, plot_w, plot_h, lo, span);
    let _ = write!(
        svg,
        "<polyline fill=\"none\" stroke=\"{line_nw}\" stroke-width=\"2.5\" points=\"{nw_pts}\"/>\
        <polyline fill=\"none\" stroke=\"#2563eb\" stroke-width=\"1.9\" stroke-dasharray=\"6,4\" points=\"{liq_pts}\"/>\
        <text x=\"{pad_l}\" y=\"{:.1}\" font-size=\"11\" fill=\"{axis_col}\">{}</text>\
        <text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"end\" font-size=\"11\" fill=\"{axis_col}\">{}</text></svg>",
        h - 12.0,
        recs.first().map(|r| r.date.to_string()).unwrap_or_default(),
        pad_l + plot_w,
        h - 12.0,
        recs.last().map(|r| r.date.to_string()).unwrap_or_default()
    );
    svg
}

/// Render Account Balances multi-series SVG chart with human-readable legend titles.
pub fn render_balances_svg(ledger: &Ledger, dark: bool) -> String {
    let recs = &ledger.daily_records;
    if recs.is_empty() {
        return String::new();
    }
    let keys: Vec<String> = recs[0].accounts.keys().cloned().collect();
    if keys.is_empty() {
        return render_net_worth_svg(ledger, dark);
    }
    let (w, h, pad_l, pad_r, pad_t, pad_b) = (920.0, 440.0, 74.0, 24.0, 62.0, 44.0);
    let plot_w = w - pad_l - pad_r;
    let plot_h = h - pad_t - pad_b;
    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    for r in recs {
        for k in &keys {
            if let Some(&v) = r.accounts.get(k) {
                lo = lo.min(v);
                hi = hi.max(v);
            }
        }
    }
    let span = (hi - lo).max(1.0);
    let grid_col = if dark { "#334155" } else { "#e2e8f0" };
    let axis_col = if dark { "#94a3b8" } else { "#475569" };
    let mut svg = svg_frame_start(w, h, "Account Balances Over Time", dark);

    for tick in 0..=4 {
        let frac = tick as f64 / 4.0;
        let y = pad_t + (1.0 - frac) * plot_h;
        let tick_dollars = lo + frac * span;
        let _ = write!(
            svg,
            "<line x1=\"{pad_l}\" y1=\"{y:.1}\" x2=\"{:.1}\" y2=\"{y:.1}\" stroke=\"{grid_col}\" stroke-dasharray=\"3,3\"/>\
            <text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"end\" font-size=\"11\" fill=\"{axis_col}\">{}</text>",
            pad_l + plot_w,
            pad_l - 8.0,
            y + 4.0,
            format_compact_dollar(tick_dollars)
        );
    }

    let mut legend_x = pad_l;
    for (idx, k) in keys.iter().enumerate() {
        let color = PALETTE[idx % PALETTE.len()];
        let vals: Vec<f64> = recs.iter().map(|r| r.accounts.get(k).copied().unwrap_or(0.0)).collect();
        let pts = polyline_points(&vals, pad_l, pad_t, plot_w, plot_h, lo, span);
        let label = humanize_account_label(k);
        let _ = write!(svg, "<polyline fill=\"none\" stroke=\"{color}\" stroke-width=\"2.1\" points=\"{pts}\"/>");
        if legend_x < w - 120.0 {
            let _ = write!(
                svg,
                "<circle cx=\"{:.1}\" cy=\"44\" r=\"4\" fill=\"{color}\"/>\
                <text x=\"{:.1}\" y=\"48\" font-size=\"11\" fill=\"{axis_col}\">{}</text>",
                legend_x,
                legend_x + 8.0,
                escape_xml(&label)
            );
            legend_x += 18.0 + (label.len() as f64 * 6.8).max(52.0);
        }
    }
    let _ = write!(
        svg,
        "<text x=\"{pad_l}\" y=\"{:.1}\" font-size=\"11\" fill=\"{axis_col}\">{}</text>\
        <text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"end\" font-size=\"11\" fill=\"{axis_col}\">{}</text></svg>",
        h - 12.0,
        recs.first().map(|r| r.date.to_string()).unwrap_or_default(),
        pad_l + plot_w,
        h - 12.0,
        recs.last().map(|r| r.date.to_string()).unwrap_or_default()
    );
    svg
}

/// Render Monthly Cashflow SVG chart (income vs expense bars + net line).
pub fn render_cashflow_svg(ledger: &Ledger, dark: bool) -> String {
    let rows = calc_monthly_rollup(ledger);
    if rows.is_empty() {
        return String::new();
    }
    let (w, h, pad_l, pad_r, pad_t, pad_b) = (920.0, 420.0, 74.0, 24.0, 48.0, 44.0);
    let plot_w = w - pad_l - pad_r;
    let plot_h = h - pad_t - pad_b;
    let mut lo = 0.0_f64;
    let mut hi = 1.0_f64;
    for r in &rows {
        lo = lo.min(r.net_cashflow).min(0.0);
        hi = hi.max(r.income).max(r.expenses).max(r.net_cashflow);
    }
    let span = (hi - lo).max(1.0);
    let zero_y = pad_t + (1.0 - (0.0 - lo) / span) * plot_h;
    let axis_col = if dark { "#94a3b8" } else { "#475569" };
    let mut svg = svg_frame_start(w, h, "Monthly Cashflow", dark);
    let group_w = plot_w / rows.len() as f64;
    let bar_w = (group_w * 0.34).clamp(2.0, 18.0);
    let mut net_pts = String::new();
    for (idx, r) in rows.iter().enumerate() {
        let cx = pad_l + (idx as f64 + 0.5) * group_w;
        let inc_h = (r.income / span) * plot_h;
        let exp_h = (r.expenses / span) * plot_h;
        let net_y = pad_t + (1.0 - (r.net_cashflow - lo) / span) * plot_h;
        let _ = write!(
            svg,
            "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{bar_w:.1}\" height=\"{inc_h:.1}\" fill=\"#10b981\" opacity=\"0.85\"/>\
            <rect x=\"{:.1}\" y=\"{:.1}\" width=\"{bar_w:.1}\" height=\"{exp_h:.1}\" fill=\"#ef4444\" opacity=\"0.85\"/>",
            cx - bar_w, zero_y - inc_h, cx, zero_y - exp_h
        );
        let _ = write!(net_pts, "{cx:.1},{net_y:.1} ");
    }
    let _ = write!(
        svg,
        "<polyline fill=\"none\" stroke=\"#2563eb\" stroke-width=\"2.2\" points=\"{net_pts}\"/>\
        <text x=\"{pad_l}\" y=\"{:.1}\" font-size=\"11\" fill=\"{axis_col}\">{}</text>\
        <text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"end\" font-size=\"11\" fill=\"{axis_col}\">{}</text></svg>",
        h - 12.0,
        rows.first().map(|r| r.month.as_str()).unwrap_or(""),
        pad_l + plot_w,
        h - 12.0,
        rows.last().map(|r| r.month.as_str()).unwrap_or("")
    );
    svg
}

/// Render Compounding Breakdown SVG comparing Total Net Worth and Total Assets.
pub fn render_compounding_svg(ledger: &Ledger, dark: bool) -> String {
    let recs = &ledger.daily_records;
    if recs.is_empty() {
        return String::new();
    }
    let (w, h, pad_l, pad_r, pad_t, pad_b) = (920.0, 420.0, 74.0, 24.0, 44.0, 44.0);
    let plot_w = w - pad_l - pad_r;
    let plot_h = h - pad_t - pad_b;
    let nw: Vec<f64> = recs.iter().map(|r| r.total_net_worth).collect();
    let assets: Vec<f64> = recs.iter().map(|r| r.total_assets).collect();
    let lo = nw.iter().chain(assets.iter()).copied().fold(f64::INFINITY, f64::min);
    let hi = nw.iter().chain(assets.iter()).copied().fold(f64::NEG_INFINITY, f64::max);
    let span = (hi - lo).max(1.0);
    let axis_col = if dark { "#94a3b8" } else { "#475569" };
    let mut svg = svg_frame_start(w, h, "Compounding Breakdown", dark);
    let nw_pts = polyline_points(&nw, pad_l, pad_t, plot_w, plot_h, lo, span);
    let asset_pts = polyline_points(&assets, pad_l, pad_t, plot_w, plot_h, lo, span);
    let _ = write!(
        svg,
        "<polyline fill=\"none\" stroke=\"#2563eb\" stroke-width=\"2.3\" points=\"{nw_pts}\"/>\
        <polyline fill=\"none\" stroke=\"#14b8a6\" stroke-width=\"1.9\" stroke-dasharray=\"5,4\" points=\"{asset_pts}\"/>\
        <text x=\"{pad_l}\" y=\"{:.1}\" font-size=\"11\" fill=\"{axis_col}\">{}</text>\
        <text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"end\" font-size=\"11\" fill=\"{axis_col}\">{}</text></svg>",
        h - 12.0,
        recs.first().map(|r| r.date.to_string()).unwrap_or_default(),
        pad_l + plot_w,
        h - 12.0,
        recs.last().map(|r| r.date.to_string()).unwrap_or_default()
    );
    svg
}

/// Render Monte Carlo quantile fan chart SVG across P5..P95.
pub fn render_monte_carlo_svg(mc: &MonteCarloResult, dark: bool) -> String {
    let Some(p50) = mc.net_worth_percentiles.get("p50") else { return String::new() };
    let (Some(p5), Some(p95), Some(p25), Some(p75)) = (
        mc.net_worth_percentiles.get("p5"),
        mc.net_worth_percentiles.get("p95"),
        mc.net_worth_percentiles.get("p25"),
        mc.net_worth_percentiles.get("p75"),
    ) else { return String::new() };
    if p50.is_empty() {
        return String::new();
    }
    let (w, h, pad_l, pad_r, pad_t, pad_b) = (920.0, 420.0, 74.0, 24.0, 44.0, 44.0);
    let plot_w = w - pad_l - pad_r;
    let plot_h = h - pad_t - pad_b;
    let lo = p5.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = p95.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let span = (hi - lo).max(1.0);
    let axis_col = if dark { "#94a3b8" } else { "#475569" };
    let mut svg = svg_frame_start(w, h, &format!("Monte Carlo Projection ({} Trials)", mc.num_runs), dark);

    let band_poly = |lower: &[f64], upper: &[f64]| -> String {
        let up_pts = polyline_points(upper, pad_l, pad_t, plot_w, plot_h, lo, span);
        let step = (lower.len() / 260).max(1);
        let mut idxs: Vec<usize> = (0..lower.len()).step_by(step).collect();
        if *idxs.last().unwrap_or(&0) != lower.len() - 1 {
            idxs.push(lower.len() - 1);
        }
        idxs.reverse();
        let denom = (lower.len() - 1).max(1) as f64;
        let mut low_pts = String::new();
        for idx in idxs {
            let x = pad_l + (idx as f64 / denom) * plot_w;
            let y = pad_t + (1.0 - (lower[idx] - lo) / span) * plot_h;
            let _ = write!(low_pts, "{x:.1},{y:.1} ");
        }
        format!("{up_pts} {low_pts}")
    };

    let p50_pts = polyline_points(p50, pad_l, pad_t, plot_w, plot_h, lo, span);
    let _ = write!(
        svg,
        "<polygon points=\"{}\" fill=\"#60a5fa\" fill-opacity=\"0.20\"/>\
        <polygon points=\"{}\" fill=\"#3b82f6\" fill-opacity=\"0.30\"/>\
        <polyline fill=\"none\" stroke=\"#1d4ed8\" stroke-width=\"2.6\" points=\"{p50_pts}\"/>\
        <text x=\"{pad_l}\" y=\"{:.1}\" font-size=\"11\" fill=\"{axis_col}\">{}</text>\
        <text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"end\" font-size=\"11\" fill=\"{axis_col}\">{}</text></svg>",
        band_poly(p5, p95),
        band_poly(p25, p75),
        h - 12.0,
        mc.dates.first().map(|d| d.to_string()).unwrap_or_default(),
        pad_l + plot_w,
        h - 12.0,
        mc.dates.last().map(|d| d.to_string()).unwrap_or_default()
    );
    svg
}

/// Render Scenario Comparison multi-line SVG chart.
pub fn render_comparison_svg(comp: &ComparisonResult, dark: bool) -> String {
    if comp.daily_net_worths.is_empty() {
        return String::new();
    }
    let (w, h, pad_l, pad_r, pad_t, pad_b) = (920.0, 440.0, 74.0, 24.0, 62.0, 44.0);
    let plot_w = w - pad_l - pad_r;
    let plot_h = h - pad_t - pad_b;
    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    for series in comp.daily_net_worths.values() {
        for &v in series {
            lo = lo.min(v);
            hi = hi.max(v);
        }
    }
    let span = (hi - lo).max(1.0);
    let axis_col = if dark { "#94a3b8" } else { "#475569" };
    let mut svg = svg_frame_start(w, h, "Scenario Comparison", dark);
    let mut lx = pad_l;
    for (idx, (name, series)) in comp.daily_net_worths.iter().enumerate() {
        let color = PALETTE[idx % PALETTE.len()];
        let pts = polyline_points(series, pad_l, pad_t, plot_w, plot_h, lo, span);
        let _ = write!(svg, "<polyline fill=\"none\" stroke=\"{color}\" stroke-width=\"2.3\" points=\"{pts}\"/>");
        let _ = write!(
            svg,
            "<circle cx=\"{:.1}\" cy=\"44\" r=\"4\" fill=\"{color}\"/>\
            <text x=\"{:.1}\" y=\"48\" font-size=\"11\" fill=\"{axis_col}\">{}</text>",
            lx,
            lx + 8.0,
            escape_xml(name)
        );
        lx += 20.0 + (name.len() as f64 * 6.8).max(56.0);
    }
    svg.push_str("</svg>");
    svg
}

/// Render Sensitivity Tornado horizontal bar SVG chart.
pub fn render_tornado_svg(sens: &SensitivityResult, dark: bool) -> String {
    if sens.table.is_empty() {
        return String::new();
    }
    let (w, h, pad_l, pad_r, pad_t, pad_b) = (920.0, 420.0, 190.0, 28.0, 48.0, 44.0);
    let plot_w = w - pad_l - pad_r;
    let plot_h = h - pad_t - pad_b;
    let deltas: Vec<(String, f64, f64)> = sens
        .table
        .iter()
        .take(12)
        .map(|r| (r.lever.clone(), r.low_ending_nw - sens.baseline_ending_nw, r.high_ending_nw - sens.baseline_ending_nw))
        .collect();
    let max_abs = deltas
        .iter()
        .flat_map(|(_, l, h)| [l.abs(), h.abs()])
        .fold(1.0_f64, f64::max);
    let zero_x = pad_l + plot_w * 0.5;
    let row_h = plot_h / deltas.len().max(1) as f64;
    let bar_h = (row_h * 0.62).clamp(8.0, 24.0);
    let axis_col = if dark { "#94a3b8" } else { "#475569" };
    let mut svg = svg_frame_start(w, h, "Sensitivity Analysis (Tornado)", dark);
    let _ = write!(svg, "<line x1=\"{zero_x:.1}\" y1=\"{pad_t}\" x2=\"{zero_x:.1}\" y2=\"{:.1}\" stroke=\"{axis_col}\"/>", pad_t + plot_h);
    for (idx, (label, lo_d, hi_d)) in deltas.iter().enumerate() {
        let cy = pad_t + (idx as f64 + 0.5) * row_h;
        let lo_w = (lo_d.abs() / max_abs) * (plot_w * 0.45);
        let hi_w = (hi_d.abs() / max_abs) * (plot_w * 0.45);
        let lo_x = if *lo_d < 0.0 { zero_x - lo_w } else { zero_x };
        let hi_x = if *hi_d < 0.0 { zero_x - hi_w } else { zero_x };
        let _ = write!(
            svg,
            "<text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"end\" font-size=\"11\" fill=\"{axis_col}\">{}</text>\
            <rect x=\"{lo_x:.1}\" y=\"{:.1}\" width=\"{lo_w:.1}\" height=\"{bar_h:.1}\" fill=\"#dc2626\" opacity=\"0.8\"/>\
            <rect x=\"{hi_x:.1}\" y=\"{:.1}\" width=\"{hi_w:.1}\" height=\"{bar_h:.1}\" fill=\"#16a34a\" opacity=\"0.8\"/>",
            pad_l - 10.0,
            cy + 4.0,
            escape_xml(label),
            cy - bar_h / 2.0,
            cy - bar_h / 2.0
        );
    }
    svg.push_str("</svg>");
    svg
}
