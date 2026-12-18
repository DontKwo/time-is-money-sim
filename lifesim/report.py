import html
from typing import Any, Dict
import pandas as pd

from .config import ScenarioModel
from .ledger import Ledger
from .analysis import monthly_rollup_df, category_summary_df
from .theme import REPORT_CSS


def _generate_svg_chart(ledger: Ledger) -> str:
    recs = ledger.daily_records
    if not recs:
        return ""
    width, height = 820, 320
    pad_l, pad_r, pad_t, pad_b = 58, 20, 34, 38
    plot_w = width - pad_l - pad_r
    plot_h = height - pad_t - pad_b
    nw_vals = [float(r.get("total_net_worth", 0.0)) for r in recs]
    liq_vals = [float(r.get("liquid_net_worth", 0.0)) for r in recs]
    all_vals = nw_vals + liq_vals
    lo = min(all_vals)
    hi = max(all_vals)
    span = (hi - lo) if hi > lo else 1.0

    def to_points(vals: list[float]) -> str:
        step = max(1, len(vals) // 240)
        idxs = list(range(0, len(vals), step))
        if idxs[-1] != len(vals) - 1:
            idxs.append(len(vals) - 1)
        denom = max(1, len(vals) - 1)
        pts = [
            f"{pad_l + (idx / denom) * plot_w:.1f},{pad_t + (1.0 - (vals[idx] - lo) / span) * plot_h:.1f}"
            for idx in idxs
        ]
        return " ".join(pts)

    date_index = {str(r["date"]): idx for idx, r in enumerate(recs)}
    denom_all = max(1, len(recs) - 1)
    markers = []
    axis_bottom = pad_t + plot_h
    axis_right = pad_l + plot_w
    title_x = width // 2
    footer_y = height - 10
    label_y = pad_t + 14
    for goal_res in ledger.goal_results:
        if not goal_res.get("achieved"):
            continue
        g_idx = date_index.get(str(goal_res.get("achieved_date", "")))
        if g_idx is None:
            continue
        gx = pad_l + (g_idx / denom_all) * plot_w
        g_label = html.escape(str(goal_res.get("name", "Goal")))
        markers.append(
            f'<line x1="{gx:.1f}" y1="{pad_t}" x2="{gx:.1f}" y2="{axis_bottom}" stroke="#16a34a" stroke-dasharray="3,3" stroke-width="1.2"/>'
            f'<text x="{gx + 4:.1f}" y="{label_y}" fill="#15803d" font-size="11">{g_label}</text>'
        )

    parts = [
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width} {height}" width="{width}" height="{height}">',
        f'<rect width="{width}" height="{height}" fill="#ffffff"/>',
        f'<text x="{title_x}" y="22" text-anchor="middle" font-size="14" font-weight="600" fill="#111827">Net Worth Over Time</text>',
        f'<line x1="{pad_l}" y1="{pad_t}" x2="{pad_l}" y2="{axis_bottom}" stroke="#d1d5db"/>',
        f'<line x1="{pad_l}" y1="{axis_bottom}" x2="{axis_right}" y2="{axis_bottom}" stroke="#d1d5db"/>',
        *markers,
        f'<polyline fill="none" stroke="#111827" stroke-width="2.4" points="{to_points(nw_vals)}"/>',
        f'<polyline fill="none" stroke="#2563eb" stroke-width="1.8" stroke-dasharray="5,4" points="{to_points(liq_vals)}"/>',
        f'<text x="{pad_l}" y="{footer_y}" font-size="11" fill="#4b5563">{html.escape(str(recs[0]["date"]))}</text>',
        f'<text x="{axis_right}" y="{footer_y}" text-anchor="end" font-size="11" fill="#4b5563">{html.escape(str(recs[-1]["date"]))}</text>',
        "</svg>",
    ]
    return "".join(parts)


def generate_html_report(scenario: ScenarioModel, ledger: Ledger, filename: str) -> None:
    # Gather summary metrics
    metrics = ledger.metrics
    nw_metrics = metrics.get("net_worth", {})
    cashflow_metrics = metrics.get("cashflow", {})
    liquidity_metrics = metrics.get("liquidity", {})

    # Calculate cash runway
    cash_runway_days = "N/A"
    tx_df = ledger.to_df()
    if not tx_df.empty:
        non_transfers = tx_df[tx_df["tx_kind"] != "transfer"]
        expense_tx = non_transfers[non_transfers["amount"] < 0]

        # Calculate daily expenses from trailing 90 days if possible
        if not expense_tx.empty:
            last_date = pd.to_datetime(tx_df["date"].iloc[-1])
            cutoff_date = last_date - pd.Timedelta(days=90)
            recent_expenses = expense_tx[pd.to_datetime(expense_tx["date"]) >= cutoff_date]

            if not recent_expenses.empty:
                total_recent_spending = abs(float(recent_expenses["amount"].sum()))
                days_in_period = (last_date - cutoff_date).days
                if days_in_period > 0:
                    daily_expense = total_recent_spending / days_in_period
                    ending_liquid = nw_metrics.get("ending_liquid", 0)
                    if daily_expense > 0:
                        runway = ending_liquid / daily_expense
                        cash_runway_days = f"{runway:.0f} days"

    # Tables
    monthly_df = monthly_rollup_df(ledger)
    monthly_html = monthly_df.to_html(index=False, classes="table table-striped") if not monthly_df.empty else "<p>No monthly cashflow data.</p>"

    cat_df = category_summary_df(ledger)
    cat_html = cat_df.to_html(index=False, classes="table table-striped") if not cat_df.empty else "<p>No category expenses.</p>"

    goals = ledger.goal_results
    if goals:
        goals_df = pd.DataFrame(goals)
        goals_html = goals_df.to_html(index=False, classes="table table-striped")
    else:
        goals_html = "<p>No goals defined.</p>"

    svg_chart = _generate_svg_chart(ledger)

    # HTML Template
    html_content = f"""<!DOCTYPE html>
<html lang="en">
<head>
    <meta charset="UTF-8">
    <meta name="viewport" content="width=device-width, initial-scale=1.0">
    <title>TimeIsMoneySim - Report</title>
    <style>
{REPORT_CSS}
    </style>
</head>
<body>
    <h1>TimeIsMoneySim - Financial Report</h1>

    <div class="section">
        <h2>Executive Summary</h2>
        <div class="summary-cards">
            <div class="card">
                <h3>Starting Net Worth</h3>
                <p>${nw_metrics.get('starting', 0):,.2f}</p>
            </div>
            <div class="card">
                <h3>Ending Net Worth</h3>
                <p>${nw_metrics.get('ending', 0):,.2f}</p>
            </div>
            <div class="card">
                <h3>CAGR</h3>
                <p>{nw_metrics.get('cagr', 0):.2%}</p>
            </div>
            <div class="card">
                <h3>Savings Rate</h3>
                <p>{cashflow_metrics.get('savings_rate', 0):.2%}</p>
            </div>
            <div class="card">
                <h3>Cash Runway</h3>
                <p>{cash_runway_days}</p>
            </div>
            <div class="card">
                <h3>Lowest Checking</h3>
                <p>${liquidity_metrics.get('lowest_checking', 0):,.2f}</p>
            </div>
        </div>
    </div>

    <div class="section">
        <h2>Net Worth Chart</h2>
        <div class="chart-container">
            {svg_chart}
        </div>
    </div>

    <div class="section">
        <h2>Monthly Cashflow</h2>
        {monthly_html}
    </div>

    <div class="section">
        <h2>Expense Categories</h2>
        {cat_html}
    </div>

    <div class="section">
        <h2>Goal Milestones</h2>
        {goals_html}
    </div>
</body>
</html>
"""

    with open(filename, "w", encoding="utf-8") as out_file:
        out_file.write(html_content)
