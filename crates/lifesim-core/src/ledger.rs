use chrono::NaiveDate;
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::{py_round_dp, ScenarioModel};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LedgerRecord {
    pub date: NaiveDate,
    pub flow: String,
    pub amount: f64,
    pub account: String,
    pub balance: f64,
    pub category: String,
    pub tx_kind: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DailyRecord {
    pub date: NaiveDate,
    pub total_net_worth: f64,
    pub liquid_net_worth: f64,
    pub vested_net_worth: f64,
    pub total_assets: f64,
    pub total_debt: f64,
    #[serde(flatten)]
    pub accounts: IndexMap<String, f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GoalResult {
    pub name: String,
    pub kind: String,
    pub target_amount: f64,
    pub achieved: bool,
    pub achieved_date: Option<String>,
    pub days_to_achieve: Option<i64>,
    pub target_date: Option<String>,
    pub on_track: bool,
    pub progress_pct: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NetWorthMetrics {
    pub starting: f64,
    pub ending: f64,
    pub min: f64,
    pub min_date: String,
    pub max: f64,
    pub max_date: String,
    pub change: f64,
    pub cagr: f64,
    pub starting_liquid: f64,
    pub ending_liquid: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LiquidityMetrics {
    pub lowest_checking: f64,
    pub lowest_checking_date: String,
    pub days_overdrawn: i64,
    pub days_below_500: i64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CashflowMetrics {
    pub total_income: f64,
    pub total_spending: f64,
    pub net_savings: f64,
    pub savings_rate: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Metrics {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub net_worth: Option<NetWorthMetrics>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub liquidity: Option<LiquidityMetrics>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cashflow: Option<CashflowMetrics>,
    pub goals: Vec<GoalResult>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Ledger {
    pub records: Vec<LedgerRecord>,
    pub daily_records: Vec<DailyRecord>,
    pub metrics: Metrics,
    pub goal_results: Vec<GoalResult>,
    #[serde(skip)]
    pub inflation_indices: HashMap<NaiveDate, f64>,
}

impl Ledger {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn append_full(
        &mut self,
        tx_date: NaiveDate,
        flow: &str,
        amount_cents: i64,
        account: &str,
        balance_cents: i64,
        category: &str,
        tx_kind: &str,
    ) {
        self.records.push(LedgerRecord {
            date: tx_date,
            flow: flow.to_string(),
            amount: py_round_dp(amount_cents as f64 / 100.0, 2),
            account: account.to_string(),
            balance: py_round_dp(balance_cents as f64 / 100.0, 2),
            category: category.to_string(),
            tx_kind: tx_kind.to_string(),
        });
    }

    pub fn append(&mut self, tx_date: NaiveDate, flow: &str, amount_cents: i64, account: &str, balance_cents: i64) {
        self.append_full(tx_date, flow, amount_cents, account, balance_cents, "uncategorized", "flow");
    }

    /// Deflate ledger transactions and daily balances into start-date real dollars.
    pub fn convert_to_real_dollars(&mut self, scenario: &ScenarioModel) {
        self.daily_records = deflate_daily_records(&self.daily_records, &self.inflation_indices);
        for rec in &mut self.records {
            let factor = self.inflation_indices.get(&rec.date).copied().unwrap_or(1.0);
            if factor != 0.0 {
                rec.amount = py_round_dp(rec.amount / factor, 2);
                rec.balance = py_round_dp(rec.balance / factor, 2);
            }
        }
        self.metrics = compute_summary(scenario, self);
    }

    /// Format transaction ledger as CSV.
    pub fn to_ledger_csv(&self) -> String {
        let mut out = String::from("date,flow,amount,account,balance,category,tx_kind\n");
        for r in &self.records {
            out.push_str(&format!(
                "{},{},{:.2},{},{:.2},{},{}\n",
                r.date,
                csv_escape(&r.flow),
                r.amount,
                csv_escape(&r.account),
                r.balance,
                csv_escape(&r.category),
                csv_escape(&r.tx_kind)
            ));
        }
        out
    }

    /// Format daily snapshots as CSV.
    pub fn to_daily_csv(&self) -> String {
        let mut acc_keys: Vec<String> = Vec::new();
        for rec in &self.daily_records {
            for k in rec.accounts.keys() {
                if !acc_keys.contains(k) {
                    acc_keys.push(k.clone());
                }
            }
        }
        let mut header = vec![
            "date".to_string(),
            "total_net_worth".to_string(),
            "liquid_net_worth".to_string(),
            "vested_net_worth".to_string(),
            "total_assets".to_string(),
            "total_debt".to_string(),
        ];
        header.extend(acc_keys.clone());
        let mut out = format!("{}\n", header.join(","));
        for rec in &self.daily_records {
            let mut row = vec![
                rec.date.to_string(),
                format!("{:.2}", rec.total_net_worth),
                format!("{:.2}", rec.liquid_net_worth),
                format!("{:.2}", rec.vested_net_worth),
                format!("{:.2}", rec.total_assets),
                format!("{:.2}", rec.total_debt),
            ];
            for k in &acc_keys {
                if let Some(val) = rec.accounts.get(k) {
                    row.push(format!("{val:.2}"));
                } else {
                    row.push(String::new());
                }
            }
            out.push_str(&format!("{}\n", row.join(",")));
        }
        out
    }

    /// Format transaction ledger as JSON Lines matching Python `export_jsonl`.
    pub fn to_jsonl(&self) -> String {
        let mut out = String::new();
        for rec in &self.records {
            if let Ok(line) = serde_json::to_string(rec) {
                out.push_str(&line);
                out.push('\n');
            }
        }
        out
    }
}

fn csv_escape(val: &str) -> String {
    if val.contains(',') || val.contains('"') || val.contains('\n') {
        format!("\"{}\"", val.replace('"', "\"\""))
    } else {
        val.to_string()
    }
}

/// Adjust nominal daily records into start-date real purchasing power dollars.
pub fn deflate_daily_records(
    daily_records: &[DailyRecord],
    inflation_indices: &HashMap<NaiveDate, f64>,
) -> Vec<DailyRecord> {
    let mut out = Vec::with_capacity(daily_records.len());
    for rec in daily_records {
        let factor = inflation_indices.get(&rec.date).copied().unwrap_or(1.0);
        let mut acc_out = IndexMap::with_capacity(rec.accounts.len());
        for (k, v) in &rec.accounts {
            acc_out.insert(k.clone(), py_round_dp(*v / factor, 2));
        }
        out.push(DailyRecord {
            date: rec.date,
            total_net_worth: py_round_dp(rec.total_net_worth / factor, 2),
            liquid_net_worth: py_round_dp(rec.liquid_net_worth / factor, 2),
            vested_net_worth: py_round_dp(rec.vested_net_worth / factor, 2),
            total_assets: py_round_dp(rec.total_assets / factor, 2),
            total_debt: py_round_dp(rec.total_debt / factor, 2),
            accounts: acc_out,
        });
    }
    out
}

/// Compute net worth, liquidity, cashflow, and goal summary metrics.
pub fn compute_summary(scenario: &ScenarioModel, ledger: &Ledger) -> Metrics {
    let mut metrics = Metrics {
        net_worth: None,
        liquidity: None,
        cashflow: None,
        goals: ledger.goal_results.clone(),
    };
    if let (Some(first), Some(last)) = (ledger.daily_records.first(), ledger.daily_records.last()) {
        let start_nw = first.total_net_worth;
        let end_nw = last.total_net_worth;
        let mut min_nw = start_nw;
        let mut min_nw_date = first.date.to_string();
        let mut max_nw = start_nw;
        let mut max_nw_date = min_nw_date.clone();

        let has_checking = first.accounts.contains_key("checking");
        let mut lowest_chk = first.accounts.get("checking").copied().unwrap_or(0.0);
        let mut lowest_chk_date = min_nw_date.clone();
        let mut days_overdrawn = 0;
        let mut days_below_500 = 0;

        for rec in &ledger.daily_records {
            let nw = rec.total_net_worth;
            let d_str = rec.date.to_string();
            if nw < min_nw {
                min_nw = nw;
                min_nw_date = d_str.clone();
            }
            if nw > max_nw {
                max_nw = nw;
                max_nw_date = d_str.clone();
            }
            if has_checking {
                let chk = rec.accounts.get("checking").copied().unwrap_or(0.0);
                if chk < lowest_chk {
                    lowest_chk = chk;
                    lowest_chk_date = d_str;
                }
                if chk < 0.0 {
                    days_overdrawn += 1;
                } else if chk < 500.0 {
                    days_below_500 += 1;
                }
            }
        }

        let years_horizon = (scenario.days.unwrap_or(30) as f64 / 365.25).max(0.001);
        let cagr = if start_nw > 0.0 && end_nw > 0.0 {
            (end_nw / start_nw).powf(1.0 / years_horizon) - 1.0
        } else {
            0.0
        };
        metrics.net_worth = Some(NetWorthMetrics {
            starting: py_round_dp(start_nw, 2),
            ending: py_round_dp(end_nw, 2),
            min: py_round_dp(min_nw, 2),
            min_date: min_nw_date,
            max: py_round_dp(max_nw, 2),
            max_date: max_nw_date,
            change: py_round_dp(end_nw - start_nw, 2),
            cagr: py_round_dp(cagr, 4),
            starting_liquid: py_round_dp(first.liquid_net_worth, 2),
            ending_liquid: py_round_dp(last.liquid_net_worth, 2),
        });
        if !has_checking {
            lowest_chk = 0.0;
            lowest_chk_date = scenario.start.to_string();
        }
        metrics.liquidity = Some(LiquidityMetrics {
            lowest_checking: py_round_dp(lowest_chk, 2),
            lowest_checking_date: lowest_chk_date,
            days_overdrawn,
            days_below_500,
        });
    }

    if !ledger.records.is_empty() {
        let mut total_income = 0.0;
        let mut total_spending = 0.0;
        for tx in &ledger.records {
            if tx.tx_kind == "transfer" {
                continue;
            }
            if tx.amount > 0.0 {
                total_income += tx.amount;
            } else if tx.amount < 0.0 {
                total_spending -= tx.amount;
            }
        }
        metrics.cashflow = Some(CashflowMetrics {
            total_income: py_round_dp(total_income, 2),
            total_spending: py_round_dp(total_spending, 2),
            net_savings: py_round_dp(total_income - total_spending, 2),
            savings_rate: py_round_dp((total_income - total_spending) / total_income.max(1.0), 4),
        });
    }
    metrics
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonthlyRollupRow {
    pub month: String,
    pub income: f64,
    pub expenses: f64,
    pub net_cashflow: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CategorySummaryRow {
    pub category: String,
    pub total: f64,
    pub share_of_spending: f64,
}

/// Aggregate monthly non-transfer income, expenses, and net cashflow.
pub fn calc_monthly_rollup(ledger: &Ledger) -> Vec<MonthlyRollupRow> {
    let mut map: std::collections::BTreeMap<String, (f64, f64)> = std::collections::BTreeMap::new();
    for tx in &ledger.records {
        if tx.tx_kind == "transfer" {
            continue;
        }
        let ym = tx.date.format("%Y-%m").to_string();
        let entry = map.entry(ym).or_insert((0.0, 0.0));
        if tx.amount > 0.0 {
            entry.0 += tx.amount;
        } else if tx.amount < 0.0 {
            entry.1 -= tx.amount;
        }
    }
    map.into_iter()
        .map(|(month, (inc, exp))| MonthlyRollupRow {
            month,
            income: py_round_dp(inc, 2),
            expenses: py_round_dp(exp, 2),
            net_cashflow: py_round_dp(inc - exp, 2),
        })
        .collect()
}

/// Summarize non-transfer expenses grouped descending by category.
pub fn calc_category_summary(ledger: &Ledger) -> Vec<CategorySummaryRow> {
    let mut map: std::collections::BTreeMap<String, f64> = std::collections::BTreeMap::new();
    let mut grand_total = 0.0;
    for tx in &ledger.records {
        if tx.tx_kind == "transfer" || tx.amount >= 0.0 {
            continue;
        }
        let amt = -tx.amount;
        grand_total += amt;
        *map.entry(tx.category.clone()).or_insert(0.0) += amt;
    }
    let denom = grand_total.max(1e-6);
    let mut rows: Vec<CategorySummaryRow> = map
        .into_iter()
        .map(|(category, total)| CategorySummaryRow {
            category,
            total: py_round_dp(total, 2),
            share_of_spending: py_round_dp(total / denom, 4),
        })
        .collect();
    rows.sort_by(|a, b| b.total.partial_cmp(&a.total).unwrap_or(std::cmp::Ordering::Equal));
    rows
}
