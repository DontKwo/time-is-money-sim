use chrono::NaiveDate;
use indexmap::IndexMap;
use std::collections::HashMap;

use crate::accounts::is_liability_kind;
use crate::ledger::GoalResult;
use crate::py_round_dp;
use crate::types::{AccountModel, GoalModel};

/// Track goal achievement dates, progress percentages, and FIRE milestones.
#[derive(Debug, Clone)]
pub struct GoalTracker {
    pub goals: Vec<GoalModel>,
    pub results: Vec<GoalResult>,
    pub achieved_flags: Vec<bool>,
}

impl GoalTracker {
    pub fn new(goals: &[GoalModel]) -> Self {
        let results = goals
            .iter()
            .map(|g| GoalResult {
                name: g.name.clone(),
                kind: g.kind.clone(),
                target_amount: g.target_amount,
                achieved: false,
                achieved_date: None,
                days_to_achieve: None,
                target_date: g.target_date.map(|d| d.to_string()),
                on_track: true,
                progress_pct: 0.0,
            })
            .collect();
        let achieved_flags = vec![false; goals.len()];
        Self {
            goals: goals.to_vec(),
            results,
            achieved_flags,
        }
    }

    pub fn evaluate_daily(
        &mut self,
        current_date: NaiveDate,
        sim_start: NaiveDate,
        balances_cents: &HashMap<String, i64>,
        total_net_worth: f64,
        liquid_net_worth: f64,
        invested_dollars: f64,
        annual_expense_estimate: f64,
        accounts: &IndexMap<String, AccountModel>,
    ) {
        let total_debt_dollars: f64 = accounts
            .iter()
            .filter(|(_, cfg)| is_liability_kind(&cfg.kind))
            .filter_map(|(name, _)| balances_cents.get(name).copied())
            .filter(|&b| b < 0)
            .map(|b| (-b) as f64 / 100.0)
            .sum();

        for (idx, goal) in self.goals.iter().enumerate() {
            let mut is_met = false;
            let mut current_val = 0.0;
            let mut target_val = goal.target_amount;

            match goal.kind.as_str() {
                "net_worth" => {
                    current_val = total_net_worth;
                    is_met = total_net_worth >= target_val;
                }
                "liquid_net_worth" => {
                    current_val = liquid_net_worth;
                    is_met = liquid_net_worth >= target_val;
                }
                "account_balance" => {
                    if let Some(acc) = &goal.account {
                        current_val = balances_cents.get(acc).copied().unwrap_or(0) as f64 / 100.0;
                        is_met = current_val >= target_val;
                    }
                }
                "debt_free" => {
                    current_val = total_debt_dollars;
                    is_met = total_debt_dollars <= 0.0;
                }
                "emergency_months" => {
                    let monthly_exp = if annual_expense_estimate > 0.0 {
                        annual_expense_estimate / 12.0
                    } else {
                        1.0
                    };
                    current_val = liquid_net_worth / monthly_exp.max(1.0);
                    is_met = current_val >= target_val;
                }
                "financial_independence" => {
                    let fi_number = if target_val > 0.0 {
                        target_val
                    } else {
                        annual_expense_estimate / goal.swr.max(0.01)
                    };
                    target_val = fi_number;
                    current_val = invested_dollars;
                    is_met = fi_number > 0.0 && invested_dollars >= fi_number;
                }
                "coast_fire" => {
                    let years_to_ret = goal.retirement_age_years_away.unwrap_or(20.0);
                    let elapsed_years = (current_date - sim_start).num_days() as f64 / 365.25;
                    let remaining_years = (years_to_ret - elapsed_years).max(0.0);
                    let fi_number = if target_val > 0.0 {
                        target_val
                    } else if annual_expense_estimate > 0.0 {
                        annual_expense_estimate / goal.swr.max(0.01)
                    } else {
                        1_000_000.0
                    };
                    let coast_number = fi_number / (1.0 + goal.real_return_assumption).powf(remaining_years);
                    target_val = coast_number;
                    current_val = invested_dollars;
                    is_met = coast_number > 0.0 && invested_dollars >= coast_number;
                }
                _ => {}
            }

            let res = &mut self.results[idx];
            if goal.kind == "debt_free" {
                res.progress_pct = if total_debt_dollars <= 0.0 { 100.0 } else { 0.0 };
            } else if target_val > 0.0 {
                let raw_pct = (current_val / target_val) * 100.0;
                res.progress_pct = py_round_dp(raw_pct.clamp(0.0, 100.0), 1);
            }
            if !self.achieved_flags[idx] && is_met {
                self.achieved_flags[idx] = true;
                res.achieved = true;
                res.achieved_date = Some(current_date.to_string());
                res.days_to_achieve = Some((current_date - sim_start).num_days());
                res.progress_pct = 100.0;
            }
            if let Some(td) = goal.target_date {
                if current_date > td && !res.achieved {
                    res.on_track = false;
                }
            }
        }
    }
}
