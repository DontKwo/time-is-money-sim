use crate::charts::render_net_worth_svg;
use crate::ledger::{calc_category_summary, calc_monthly_rollup, Ledger};
use rusqlite::{params, Connection};
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

/// Export ledger transactions and daily snapshots into a SQLite database file.
pub fn export_ledger_to_sqlite(ledger: &Ledger, db_path: &Path) -> Result<(), String> {
    if let Some(parent) = db_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| format!("Failed creating parent dir: {e}"))?;
        }
    }
    let mut conn = Connection::open(db_path).map_err(|e| format!("Failed opening SQLite db: {e}"))?;
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS transactions (
            date TEXT, flow TEXT, amount REAL, account TEXT, balance REAL, category TEXT, tx_kind TEXT
        );
        CREATE INDEX IF NOT EXISTS idx_transactions_date ON transactions(date);
        CREATE INDEX IF NOT EXISTS idx_transactions_category ON transactions(category);",
    )
    .map_err(|e| format!("SQLite schema error: {e}"))?;

    let tx = conn.transaction().map_err(|e| format!("SQLite tx start error: {e}"))?;
    {
        let mut stmt = tx
            .prepare("INSERT INTO transactions (date, flow, amount, account, balance, category, tx_kind) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)")
            .map_err(|e| format!("SQLite prepare error: {e}"))?;
        for r in &ledger.records {
            stmt.execute(params![
                r.date.to_string(),
                r.flow,
                r.amount,
                r.account,
                r.balance,
                r.category,
                r.tx_kind
            ])
            .map_err(|e| format!("SQLite insert error: {e}"))?;
        }
    }
    tx.commit().map_err(|e| format!("SQLite commit error: {e}"))?;

    let mut account_names: Vec<String> = Vec::new();
    for rec in &ledger.daily_records {
        for k in rec.accounts.keys() {
            if !account_names.contains(k) {
                account_names.push(k.clone());
            }
        }
    }

    let mut cols_sql = String::from(
        "date TEXT, total_net_worth REAL, liquid_net_worth REAL, vested_net_worth REAL, total_assets REAL, total_debt REAL",
    );
    for acc in &account_names {
        let escaped = acc.replace('"', "\"\"");
        let _ = write!(cols_sql, ", \"{escaped}\" REAL");
    }
    let ddl = format!(
        "CREATE TABLE IF NOT EXISTS daily_records ({cols_sql});\
        CREATE INDEX IF NOT EXISTS idx_daily_records_date ON daily_records(date);"
    );
    conn.execute_batch(&ddl).map_err(|e| format!("SQLite daily schema error: {e}"))?;

    let mut col_list = vec![
        "date".to_string(),
        "total_net_worth".to_string(),
        "liquid_net_worth".to_string(),
        "vested_net_worth".to_string(),
        "total_assets".to_string(),
        "total_debt".to_string(),
    ];
    for acc in &account_names {
        col_list.push(format!("\"{}\"", acc.replace('"', "\"\"")));
    }
    let placeholders: Vec<String> = (1..=col_list.len()).map(|i| format!("?{i}")).collect();
    let insert_sql = format!("INSERT INTO daily_records ({}) VALUES ({})", col_list.join(", "), placeholders.join(", "));

    let tx_daily = conn.transaction().map_err(|e| format!("SQLite daily tx error: {e}"))?;
    {
        let mut stmt = tx_daily.prepare(&insert_sql).map_err(|e| format!("SQLite daily prepare error: {e}"))?;
        for rec in &ledger.daily_records {
            let mut values: Vec<rusqlite::types::Value> = vec![
                rec.date.to_string().into(),
                rec.total_net_worth.into(),
                rec.liquid_net_worth.into(),
                rec.vested_net_worth.into(),
                rec.total_assets.into(),
                rec.total_debt.into(),
            ];
            for acc in &account_names {
                match rec.accounts.get(acc) {
                    Some(&v) => values.push(v.into()),
                    None => values.push(rusqlite::types::Value::Null),
                }
            }
            stmt.execute(rusqlite::params_from_iter(values.iter()))
                .map_err(|e| format!("SQLite daily insert error: {e}"))?;
        }
    }
    tx_daily.commit().map_err(|e| format!("SQLite daily commit error: {e}"))?;
    Ok(())
}

use std::sync::LazyLock;

static FONT_RESOLVER: LazyLock<resvg::usvg::FontdbResolver> =
    LazyLock::new(resvg::usvg::FontdbResolver::system);

/// Rasterize an SVG document to PNG bytes at native scale via resvg.
pub fn rasterize_svg_to_png(svg_text: &str) -> Result<Vec<u8>, String> {
    let opt = resvg::usvg::Options::default();
    let resolvers = resvg::usvg::Resolvers {
        font: &*FONT_RESOLVER,
        ..resvg::usvg::Resolvers::default()
    };
    let tree = resvg::usvg::Tree::from_str(svg_text, &opt, &resolvers)
        .map_err(|e| format!("SVG parse error: {e}"))?;
    let size = tree.size().to_int_size();
    let mut pixmap = resvg::tiny_skia::Pixmap::new(size.width(), size.height())
        .ok_or_else(|| "Failed allocating PNG pixmap".to_string())?;
    resvg::render(&tree, resvg::tiny_skia::Transform::identity(), &mut pixmap.as_mut());
    pixmap.encode_png().map_err(|e| format!("PNG encode error: {e}"))
}

/// Write an SVG document as a PNG file on disk.
pub fn write_svg_as_png(svg_text: &str, out_path: &Path) -> Result<(), String> {
    if let Some(parent) = out_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|e| format!("Failed creating output dir: {e}"))?;
        }
    }
    let bytes = rasterize_svg_to_png(svg_text)?;
    fs::write(out_path, bytes).map_err(|e| format!("Failed writing PNG {}: {e}", out_path.display()))
}

/// Build standalone HTML financial summary report matching CLI --out-html.
pub fn build_html_report(ledger: &Ledger) -> String {
    let nw = ledger.metrics.net_worth.clone().unwrap_or_default();
    let cf = ledger.metrics.cashflow.clone().unwrap_or_default();
    let liq = ledger.metrics.liquidity.clone().unwrap_or_default();
    let svg = render_net_worth_svg(ledger, false);
    let monthly = calc_monthly_rollup(ledger);
    let cats = calc_category_summary(ledger);

    let mut monthly_rows = String::new();
    for r in &monthly {
        let _ = write!(
            monthly_rows,
            "<tr><td>{}</td><td>${:.2}</td><td>${:.2}</td><td>${:.2}</td></tr>",
            r.month, r.income, r.expenses, r.net_cashflow
        );
    }
    let mut cat_rows = String::new();
    for c in &cats {
        let _ = write!(
            cat_rows,
            "<tr><td>{}</td><td>${:.2}</td><td>{:.2}%</td></tr>",
            c.category,
            c.total,
            c.share_of_spending * 100.0
        );
    }
    let mut goal_rows = String::new();
    for g in &ledger.goal_results {
        let _ = write!(
            goal_rows,
            "<tr><td>{}</td><td>{}</td><td>${:.2}</td><td>{}</td><td>{}</td></tr>",
            g.name,
            g.kind,
            g.target_amount,
            if g.achieved { "Yes" } else { "No" },
            g.achieved_date.as_deref().unwrap_or("-")
        );
    }

    let report_style = crate::palette::HTML_REPORT_STYLE;
    format!(
        "<!DOCTYPE html><html lang=\"en\"><head><meta charset=\"UTF-8\">\
        <title>TimeIsMoneySim - Report</title><style>{report_style}</style></head><body>\
        <h1>TimeIsMoneySim Financial Report</h1>\
        <div class=\"cards\">\
        <div class=\"card\"><h3>Starting Net Worth</h3><p>${:.2}</p></div>\
        <div class=\"card\"><h3>Ending Net Worth</h3><p>${:.2}</p></div>\
        <div class=\"card\"><h3>CAGR</h3><p>{:.2}%</p></div>\
        <div class=\"card\"><h3>Savings Rate</h3><p>{:.2}%</p></div>\
        <div class=\"card\"><h3>Lowest Checking</h3><p>${:.2}</p></div>\
        </div>\
        <div>{svg}</div>\
        <h2>Monthly Cashflow</h2><table><tr><th>Month</th><th>Income</th><th>Expenses</th><th>Net</th></tr>{monthly_rows}</table>\
        <h2>Expense Categories</h2><table><tr><th>Category</th><th>Total</th><th>Share</th></tr>{cat_rows}</table>\
        <h2>Goal Milestones</h2><table><tr><th>Name</th><th>Kind</th><th>Target</th><th>Achieved</th><th>Date</th></tr>{goal_rows}</table>\
        </body></html>",
        nw.starting,
        nw.ending,
        nw.cagr * 100.0,
        cf.savings_rate * 100.0,
        liq.lowest_checking
    )
}
