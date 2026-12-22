use chrono::{Duration, NaiveDate};
use indexmap::IndexMap;
use std::collections::{HashMap, HashSet};

use crate::accounts::AccountManager;
use crate::ledger::Ledger;
use crate::payroll::PayrollState;
use crate::py_round;
use crate::schedule::build_fire_counts;
use crate::types::{AccountModel, FlowModel, PolicyModel};

pub fn apply_shortfall_cover(
    to_account: &str,
    required_cents: i64,
    from_accounts: &[String],
    balances: &mut HashMap<String, i64>,
    ledger: &mut Ledger,
    current_date: NaiveDate,
    minimum_balance_cents: i64,
) -> i64 {
    let cur_bal = balances.get(to_account).copied().unwrap_or(0);
    let mut target_needed = (minimum_balance_cents + required_cents) - cur_bal;
    if target_needed <= 0 {
        return 0;
    }
    let mut transferred_total = 0;
    for source in from_accounts {
        let avail = balances.get(source).copied().unwrap_or(0).max(0);
        if avail <= 0 {
            continue;
        }
        let pull = target_needed.min(avail);
        let next_src = balances[source] - pull;
        let next_dst = balances.get(to_account).copied().unwrap_or(0) + pull;
        balances.insert(source.clone(), next_src);
        balances.insert(to_account.to_string(), next_dst);
        let msg = format!("Shortfall Cover from {source} to {to_account}");
        ledger.append(current_date, &msg, pull, to_account, next_dst);
        ledger.append(current_date, &msg, -pull, source, next_src);
        transferred_total += pull;
        target_needed -= pull;
        if target_needed <= 0 {
            break;
        }
    }
    transferred_total
}

pub fn apply_payday_skim(
    policy: &PolicyModel,
    inflow_cents: i64,
    balances: &mut HashMap<String, i64>,
    ledger: &mut Ledger,
    current_date: NaiveDate,
    accounts_cfg: &IndexMap<String, AccountModel>,
    annual_contributions_ytd: &mut HashMap<String, i64>,
) -> i64 {
    if inflow_cents <= 0 {
        return 0;
    }
    let from_acc = policy.from_account.as_deref().unwrap_or("checking");
    let skim_target = if let Some(fixed) = policy.fixed_amount {
        py_round(fixed * 100.0)
    } else if let Some(pct) = policy.pct_of_inflow {
        py_round(inflow_cents as f64 * pct)
    } else {
        0
    };
    let avail = balances.get(from_acc).copied().unwrap_or(0).max(0);
    let actual_skim = skim_target.min(avail);
    if actual_skim <= 0 {
        return 0;
    }

    let to_acc = policy.to_account.as_deref().unwrap_or("savings");
    let limit = accounts_cfg.get(to_acc).and_then(|c| c.annual_contribution_limit);
    let (primary, overflow) = if let (Some(lim), true) = (limit, policy.respect_annual_limit) {
        let cap = py_round(lim * 100.0);
        let used = annual_contributions_ytd.get(to_acc).copied().unwrap_or(0);
        let room = (cap - used).max(0);
        let p = actual_skim.min(room);
        (p, actual_skim - p)
    } else {
        (actual_skim, 0)
    };

    if primary > 0 {
        let next_from = balances[from_acc] - primary;
        let next_to = balances.get(to_acc).copied().unwrap_or(0) + primary;
        balances.insert(from_acc.to_string(), next_from);
        balances.insert(to_acc.to_string(), next_to);
        *annual_contributions_ytd.entry(to_acc.to_string()).or_insert(0) += primary;
        let msg = format!("{}: {from_acc} to {to_acc}", policy.name);
        ledger.append(current_date, &msg, primary, to_acc, next_to);
        ledger.append(current_date, &msg, -primary, from_acc, next_from);
    }

    if overflow > 0 {
        if let Some(ov_target) = &policy.overflow_to_account {
            let next_from = balances[from_acc] - overflow;
            let next_ov = balances.get(ov_target).copied().unwrap_or(0) + overflow;
            balances.insert(from_acc.to_string(), next_from);
            balances.insert(ov_target.clone(), next_ov);
            let msg = format!("{} Overflow: {from_acc} to {ov_target}", policy.name);
            ledger.append(current_date, &msg, overflow, ov_target, next_ov);
            ledger.append(current_date, &msg, -overflow, from_acc, next_from);
        }
    }
    actual_skim
}

pub fn apply_excess_sweep(
    policy: &PolicyModel,
    balances: &mut HashMap<String, i64>,
    ledger: &mut Ledger,
    current_date: NaiveDate,
    accounts_cfg: &IndexMap<String, AccountModel>,
    annual_contributions_ytd: &mut HashMap<String, i64>,
) -> i64 {
    let from_acc = policy.from_account.as_deref().unwrap_or("checking");
    let cur_bal = balances.get(from_acc).copied().unwrap_or(0);
    let threshold = py_round(policy.threshold * 100.0);
    let keep_buf = py_round(policy.keep_buffer * 100.0);
    if cur_bal <= threshold {
        return 0;
    }
    let excess = cur_bal - keep_buf;
    if excess <= 0 || policy.allocations.is_empty() {
        return 0;
    }
    let total_weight: f64 = policy.allocations.iter().map(|a| a.weight).sum();
    if total_weight <= 0.0 {
        return 0;
    }

    let mut allocated_sum = 0;
    for alloc in &policy.allocations {
        let portion_cents = py_round(excess as f64 * (alloc.weight / total_weight));
        if portion_cents <= 0 {
            continue;
        }
        let target_acc = &alloc.to_account;
        let limit = accounts_cfg.get(target_acc).and_then(|c| c.annual_contribution_limit);
        let (direct, overflow) = if let (Some(lim), true) = (limit, alloc.respect_annual_limit) {
            let cap = py_round(lim * 100.0);
            let used = annual_contributions_ytd.get(target_acc).copied().unwrap_or(0);
            let room = (cap - used).max(0);
            let d = portion_cents.min(room);
            (d, portion_cents - d)
        } else {
            (portion_cents, 0)
        };
        if direct > 0 {
            let next_from = balances[from_acc] - direct;
            let next_t = balances.get(target_acc).copied().unwrap_or(0) + direct;
            balances.insert(from_acc.to_string(), next_from);
            balances.insert(target_acc.clone(), next_t);
            *annual_contributions_ytd.entry(target_acc.clone()).or_insert(0) += direct;
            let msg = format!("{} Sweep to {target_acc}", policy.name);
            ledger.append(current_date, &msg, direct, target_acc, next_t);
            ledger.append(current_date, &msg, -direct, from_acc, next_from);
            allocated_sum += direct;
        }
        if overflow > 0 {
            if let Some(ov_acc) = &alloc.overflow_to_account {
                let next_from = balances[from_acc] - overflow;
                let next_ov = balances.get(ov_acc).copied().unwrap_or(0) + overflow;
                balances.insert(from_acc.to_string(), next_from);
                balances.insert(ov_acc.clone(), next_ov);
                let msg = format!("{} Overflow to {ov_acc}", policy.name);
                ledger.append(current_date, &msg, overflow, ov_acc, next_ov);
                ledger.append(current_date, &msg, -overflow, from_acc, next_from);
                allocated_sum += overflow;
            }
        }
    }
    allocated_sum
}

pub fn apply_debt_payoff(
    policy: &PolicyModel,
    balances: &mut HashMap<String, i64>,
    ledger: &mut Ledger,
    current_date: NaiveDate,
    accounts_cfg: &IndexMap<String, AccountModel>,
    monthly_debt_payments_made: &mut HashMap<String, i64>,
) -> i64 {
    let from_acc = policy.from_account.as_deref().unwrap_or("checking");
    let buffer_cents = py_round(policy.keep_checking_buffer * 100.0);
    let checking_avail = (balances.get(from_acc).copied().unwrap_or(0) - buffer_cents).max(0);
    if checking_avail <= 0 {
        return 0;
    }
    let rem_budget = if let Some(tmb) = policy.total_monthly_budget {
        let budget = py_round(tmb * 100.0);
        let paid: i64 = policy
            .target_accounts
            .iter()
            .map(|a| monthly_debt_payments_made.get(a).copied().unwrap_or(0))
            .sum();
        let extra = py_round(policy.extra_payment * 100.0);
        extra.max(budget - paid)
    } else {
        py_round(policy.extra_payment * 100.0)
    };
    let avail_pay = checking_avail.min(rem_budget);
    if avail_pay <= 0 {
        return 0;
    }
    let mut active: Vec<String> = policy
        .target_accounts
        .iter()
        .filter(|a| balances.get(*a).copied().unwrap_or(0) < 0)
        .cloned()
        .collect();
    if active.is_empty() {
        return 0;
    }
    if policy.strategy == "avalanche" {
        active.sort_by(|a, b| {
            let apr_a = accounts_cfg.get(a).map(|c| c.apr).unwrap_or(0.0);
            let apr_b = accounts_cfg.get(b).map(|c| c.apr).unwrap_or(0.0);
            apr_b.partial_cmp(&apr_a).unwrap_or(std::cmp::Ordering::Equal).then_with(|| balances[b].cmp(&balances[a]))
        });
    } else {
        active.sort_by(|a, b| {
            let apr_a = accounts_cfg.get(a).map(|c| c.apr).unwrap_or(0.0);
            let apr_b = accounts_cfg.get(b).map(|c| c.apr).unwrap_or(0.0);
            balances[b].cmp(&balances[a]).then_with(|| apr_b.partial_cmp(&apr_a).unwrap_or(std::cmp::Ordering::Equal))
        });
    }

    let mut rem_pool = avail_pay;
    let mut total_paid = 0;
    for debt_acc in active {
        if rem_pool <= 0 {
            break;
        }
        let owed = -balances[&debt_acc];
        let pay = rem_pool.min(owed);
        let next_from = balances[from_acc] - pay;
        let next_debt = balances[&debt_acc] + pay;
        balances.insert(from_acc.to_string(), next_from);
        balances.insert(debt_acc.clone(), next_debt);
        *monthly_debt_payments_made.entry(debt_acc.clone()).or_insert(0) += pay;
        let msg = format!("{} ({}) to {debt_acc}", policy.name, policy.strategy);
        ledger.append(current_date, &msg, pay, &debt_acc, next_debt);
        ledger.append(current_date, &msg, -pay, from_acc, next_from);
        rem_pool -= pay;
        total_paid += pay;
    }
    total_paid
}

pub fn apply_emergency_fund_target(
    policy: &PolicyModel,
    balances: &mut HashMap<String, i64>,
    ledger: &mut Ledger,
    current_date: NaiveDate,
    trailing_90d_daily_expense: f64,
) -> i64 {
    let from_acc = policy.from_account.as_deref().unwrap_or("checking");
    let to_acc = policy.to_account.as_deref().unwrap_or("savings");
    let buffer = py_round(policy.keep_checking_buffer * 100.0);
    let avail = (balances.get(from_acc).copied().unwrap_or(0) - buffer).max(0);
    if avail <= 0 {
        return 0;
    }
    let target_cents = if let Some(months) = policy.target_months_expenses.filter(|_| trailing_90d_daily_expense > 0.0) {
        let monthly_dollars = trailing_90d_daily_expense * 30.4375;
        py_round(monthly_dollars * months * 100.0)
    } else if let Some(tb) = policy.target_balance {
        py_round(tb * 100.0)
    } else {
        return 0;
    };
    let cur_sav = balances.get(to_acc).copied().unwrap_or(0);
    let transfer = avail.min((target_cents - cur_sav).max(0));
    if transfer > 0 {
        let next_from = balances[from_acc] - transfer;
        let next_to = cur_sav + transfer;
        balances.insert(from_acc.to_string(), next_from);
        balances.insert(to_acc.to_string(), next_to);
        let msg = format!("{} to {to_acc}", policy.name);
        ledger.append(current_date, &msg, transfer, to_acc, next_to);
        ledger.append(current_date, &msg, -transfer, from_acc, next_from);
    }
    transfer
}

pub fn apply_portfolio_rebalance(
    policy: &PolicyModel,
    accounts_mgr: &mut AccountManager,
    ledger: &mut Ledger,
    current_date: NaiveDate,
) -> i64 {
    if policy.target_weights.is_empty() {
        return 0;
    }
    let total_port: i64 = policy
        .target_weights
        .keys()
        .map(|acc| accounts_mgr.balances.get(acc).copied().unwrap_or(0).max(0))
        .sum();
    if total_port <= 0 {
        return 0;
    }
    let mut max_drift = 0.0;
    for (acc, &w) in &policy.target_weights {
        let actual_w = accounts_mgr.balances.get(acc).copied().unwrap_or(0).max(0) as f64 / total_port as f64;
        let drift = (actual_w - w).abs();
        if drift > max_drift {
            max_drift = drift;
        }
    }
    if max_drift < policy.drift_band {
        return 0;
    }
    let mut total_rebal = 0;
    let mut sorted_weights: Vec<(&String, &f64)> = policy.target_weights.iter().collect();
    sorted_weights.sort_by_key(|(k, _)| *k);
    for (acc, &w) in sorted_weights {
        let desired = py_round(total_port as f64 * w);
        let cur = accounts_mgr.balances.get(acc).copied().unwrap_or(0);
        let delta = desired - cur;
        if delta > 0 {
            accounts_mgr.record_deposit(acc, delta);
            ledger.append(current_date, &format!("Rebalance to {acc}"), delta, acc, accounts_mgr.balances[acc]);
            total_rebal += delta;
        } else if delta < 0 {
            let wd = -delta;
            accounts_mgr.record_withdrawal(acc, wd, "", &[]);
            ledger.append(current_date, &format!("Rebalance from {acc}"), -wd, acc, accounts_mgr.balances[acc]);
        }
    }
    total_rebal
}

pub fn apply_retirement_drawdown(
    policy: &PolicyModel,
    balances: &mut HashMap<String, i64>,
    ledger: &mut Ledger,
    current_date: NaiveDate,
    payroll_state: &mut PayrollState,
) -> i64 {
    let to_acc = policy.to_account.as_deref().unwrap_or("checking");
    let needed_cents = if let Some(target) = policy.target_checking_balance {
        let tc = py_round(target * 100.0);
        (tc - balances.get(to_acc).copied().unwrap_or(0)).max(0)
    } else if let Some(fixed) = policy.fixed_withdrawal {
        py_round(fixed * 100.0)
    } else {
        return 0;
    };
    if needed_cents <= 0 {
        return 0;
    }
    let default_order = vec![
        "savings".to_string(),
        "investment".to_string(),
        "traditional_401k".to_string(),
        "traditional_ira".to_string(),
        "roth_401k".to_string(),
        "roth_ira".to_string(),
        "hsa".to_string(),
    ];
    let order = policy.withdrawal_order.as_deref().unwrap_or(&default_order);
    let gross_up_factor = 1.0 - policy.pretax_gross_up_rate;
    let mut pulled_total = 0;
    let mut rem_needed = needed_cents;

    for source_acc in order {
        let avail = balances.get(source_acc).copied().unwrap_or(0).max(0);
        if avail <= 0 {
            continue;
        }
        let is_pretax = matches!(source_acc.as_str(), "traditional_401k" | "traditional_ira");
        if is_pretax {
            let max_net = py_round(avail as f64 * gross_up_factor);
            let net_pull = rem_needed.min(max_net);
            let gross_pull = avail.min(py_round(net_pull as f64 / gross_up_factor));
            let withholding = gross_pull - net_pull;
            let next_src = balances[source_acc] - gross_pull;
            let next_dst = balances.get(to_acc).copied().unwrap_or(0) + net_pull;
            balances.insert(source_acc.clone(), next_src);
            balances.insert(to_acc.to_string(), next_dst);
            payroll_state.ytd_taxable_ordinary_cents += gross_pull;
            payroll_state.ytd_fed_withheld_cents += withholding;
            ledger.append(current_date, &format!("Drawdown Pretax from {source_acc}"), -gross_pull, source_acc, next_src);
            ledger.append(current_date, &format!("Drawdown Net to {to_acc}"), net_pull, to_acc, next_dst);
            pulled_total += net_pull;
            rem_needed -= net_pull;
        } else {
            let net_pull = rem_needed.min(avail);
            let next_src = balances[source_acc] - net_pull;
            let next_dst = balances.get(to_acc).copied().unwrap_or(0) + net_pull;
            balances.insert(source_acc.clone(), next_src);
            balances.insert(to_acc.to_string(), next_dst);
            ledger.append(current_date, &format!("Drawdown from {source_acc}"), -net_pull, source_acc, next_src);
            ledger.append(current_date, &format!("Drawdown to {to_acc}"), net_pull, to_acc, next_dst);
            pulled_total += net_pull;
            rem_needed -= net_pull;
        }
        if rem_needed <= 0 {
            break;
        }
    }
    pulled_total
}

pub fn apply_roth_conversion_ladder(
    policy: &PolicyModel,
    accounts_mgr: &mut AccountManager,
    ledger: &mut Ledger,
    current_date: NaiveDate,
    payroll_state: &mut PayrollState,
) -> i64 {
    let from_acc = policy.from_account.as_deref().unwrap_or("traditional_401k");
    let to_acc = policy.to_account.as_deref().unwrap_or("roth_ira");
    let conv_dollars = match policy.conversion_amount {
        Some(v) if v > 0.0 => v,
        _ => return 0,
    };
    let conv_cents = py_round(conv_dollars * 100.0);
    let avail = accounts_mgr.balances.get(from_acc).copied().unwrap_or(0).max(0);
    let transfer = conv_cents.min(avail);
    if transfer <= 0 {
        return 0;
    }
    let next_from = accounts_mgr.balances[from_acc] - transfer;
    let next_to = accounts_mgr.balances.get(to_acc).copied().unwrap_or(0) + transfer;
    accounts_mgr.balances.insert(from_acc.to_string(), next_from);
    accounts_mgr.balances.insert(to_acc.to_string(), next_to);
    payroll_state.ytd_taxable_ordinary_cents += transfer;
    ledger.append_full(current_date, "Roth IRA Conversion", -transfer, from_acc, next_from, "uncategorized", "transfer");
    ledger.append_full(current_date, "Roth IRA Conversion", transfer, to_acc, next_to, "uncategorized", "transfer");
    accounts_mgr.roth_conversion_seasoning.push((current_date, transfer));
    transfer
}

pub fn apply_mega_backdoor_roth(
    policy: &PolicyModel,
    balances: &mut HashMap<String, i64>,
    ledger: &mut Ledger,
    current_date: NaiveDate,
    annual_contributions_ytd: &mut HashMap<String, i64>,
) -> i64 {
    let (Some(src), Some(dst)) = (&policy.after_tax_source_account, &policy.roth_target_account) else {
        return 0;
    };
    let avail = balances.get(src).copied().unwrap_or(0).max(0);
    if avail <= 0 {
        return 0;
    }
    let mut transfer = avail;
    if let (Some(lim), true) = (policy.annual_contribution_limit, policy.respect_annual_limit) {
        let cap = py_round(lim * 100.0);
        let used = annual_contributions_ytd.get(dst).copied().unwrap_or(0);
        transfer = transfer.min((cap - used).max(0));
    }
    if transfer <= 0 {
        return 0;
    }
    let next_src = balances[src] - transfer;
    let next_dst = balances.get(dst).copied().unwrap_or(0) + transfer;
    balances.insert(src.clone(), next_src);
    balances.insert(dst.clone(), next_dst);
    *annual_contributions_ytd.entry(dst.clone()).or_insert(0) += transfer;
    ledger.append_full(current_date, "Mega-Backdoor Roth Rollover", -transfer, src, next_src, "uncategorized", "transfer");
    ledger.append_full(current_date, "Mega-Backdoor Roth Rollover", transfer, dst, next_dst, "uncategorized", "transfer");
    transfer
}

pub fn apply_sinking_fund(
    policy: &PolicyModel,
    balances: &mut HashMap<String, i64>,
    ledger: &mut Ledger,
    current_date: NaiveDate,
    flows: &[FlowModel],
) -> i64 {
    let from_acc = policy.from_account.as_deref().unwrap_or("checking");
    let to_acc = policy.to_account.as_deref().unwrap_or("savings");
    let lookahead = if policy.lookahead_days > 0 { policy.lookahead_days } else { 365 };
    let targets: HashSet<&String> = policy.target_flows.iter().collect();
    let matching: Vec<&FlowModel> = flows
        .iter()
        .filter(|f| targets.contains(&f.name) || f.tags.iter().any(|t| targets.contains(t)))
        .collect();
    if matching.is_empty() {
        return 0;
    }
    let end_win = current_date + Duration::days(i64::from(lookahead));
    let mut total_outlay = 0;
    for flow in matching {
        let fixed_val = flow.amount.fixed.unwrap_or(0.0);
        let per_event = py_round(fixed_val * 100.0);
        let fire_map = build_fire_counts(&flow.schedule, current_date, end_win, None);
        let fires: i32 = fire_map.values().sum();
        total_outlay += per_event * i64::from(fires);
    }
    if total_outlay <= 0 {
        return 0;
    }
    let exec_count = if let Some(sched) = &policy.schedule {
        build_fire_counts(sched, current_date, end_win, None).values().sum::<i32>().max(1)
    } else {
        1
    };
    let target_transfer = py_round(total_outlay as f64 / f64::from(exec_count));
    let avail = balances.get(from_acc).copied().unwrap_or(0).max(0);
    let transfer = target_transfer.min(avail);
    if transfer <= 0 {
        return 0;
    }
    let next_from = balances[from_acc] - transfer;
    let next_to = balances.get(to_acc).copied().unwrap_or(0) + transfer;
    balances.insert(from_acc.to_string(), next_from);
    balances.insert(to_acc.to_string(), next_to);
    let msg = format!("{} to {to_acc}", policy.name);
    ledger.append(current_date, &msg, transfer, to_acc, next_to);
    ledger.append(current_date, &msg, -transfer, from_acc, next_from);
    transfer
}
