use chrono::{Datelike, Duration, NaiveDate};
use indexmap::IndexMap;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use thiserror::Error;

use crate::accounts::{is_investment_kind, is_liability_kind, is_loan_kind, AccountManager};
use crate::amounts::resolve_flow_amount_cents;
use crate::events::EventManager;
use crate::goals::GoalTracker;
use crate::ledger::{compute_summary, DailyRecord, Ledger};
use crate::macro_model::MacroState;
use crate::payroll::{
    infer_pay_periods, process_bonus, process_espp_purchase, process_paycheck,
    process_rsu_vest, process_year_end_true_up, resolve_annual_salary, PayrollState,
};
use crate::policies::{
    apply_debt_payoff, apply_emergency_fund_target, apply_excess_sweep,
    apply_mega_backdoor_roth, apply_payday_skim, apply_portfolio_rebalance,
    apply_retirement_drawdown, apply_roth_conversion_ladder, apply_shortfall_cover,
    apply_sinking_fund,
};
use crate::py_round;
use crate::rmd::{compute_rmd_cents, get_rmd_age};
use crate::rng::SimRng;
use crate::schedule::{build_fire_counts, shift_date, should_fire};
use crate::taxes::{compute_april_settlement_cents, YearTaxAccumulator};
use crate::types::{PolicyModel, ScenarioModel};

#[derive(Debug, Error)]
pub enum SimError {
    #[error("Simulation cancelled by user.")]
    Cancelled,
}

fn days_in_month(year: i32, month: u32) -> u32 {
    let next = if month == 12 {
        NaiveDate::from_ymd_opt(year + 1, 1, 1)
    } else {
        NaiveDate::from_ymd_opt(year, month + 1, 1)
    }
    .expect("valid next month");
    let first = NaiveDate::from_ymd_opt(year, month, 1).expect("valid first");
    (next - first).num_days() as u32
}

/// Run a deterministic simulation using explicit seed and scenario definition.
pub fn run_simulation(scenario: &ScenarioModel, compute_metrics: bool) -> Result<Ledger, SimError> {
    run_simulation_cancellable(scenario, compute_metrics, None)
}

/// Run a daily simulation checking cancellation token each simulated day.
pub fn run_simulation_cancellable(
    scenario_in: &ScenarioModel,
    compute_metrics: bool,
    cancel_flag: Option<&AtomicBool>,
) -> Result<Ledger, SimError> {
    let mut scenario = scenario_in.clone();
    let base_seed = scenario.seed.unwrap_or(42) as u64;
    let total_days = scenario.days.unwrap_or(365).max(1);
    let sim_end_date = scenario.end.unwrap_or_else(|| scenario.start + Duration::days(i64::from(total_days - 1)));

    let mut accounts_mgr = AccountManager::new(&scenario.accounts, base_seed);
    let mut macro_state = MacroState::new(
        scenario.inflation.clone(),
        scenario.start,
        SimRng::derive(base_seed, "macro", "cpi"),
    );

    let default_account = scenario
        .accounts
        .keys()
        .next()
        .cloned()
        .unwrap_or_else(|| "checking".to_string());

    let mut paycheck_rngs: HashMap<String, SimRng> = HashMap::new();
    let mut paycheck_fire_counts: HashMap<String, HashMap<NaiveDate, i32>> = HashMap::new();
    for pc in &scenario.paychecks {
        let mut rng = SimRng::derive(base_seed, "payroll", &pc.name);
        let counts = build_fire_counts(&pc.schedule, scenario.start, sim_end_date, Some(&mut rng));
        paycheck_fire_counts.insert(pc.name.clone(), counts);
        paycheck_rngs.insert(pc.name.clone(), rng);
    }

    let mut flow_rngs: HashMap<String, SimRng> = HashMap::new();
    let mut flow_fire_counts: HashMap<String, HashMap<NaiveDate, i32>> = HashMap::new();
    for flow in &scenario.flows {
        let mut rng = SimRng::derive(base_seed, "flow", &flow.name);
        let counts = build_fire_counts(&flow.schedule, scenario.start, sim_end_date, Some(&mut rng));
        flow_fire_counts.insert(flow.name.clone(), counts);
        flow_rngs.insert(flow.name.clone(), rng);
    }

    let mut last_executed_flow_cents: HashMap<String, i64> = HashMap::new();
    let mut ledger = Ledger::new();
    let mut current_tax_year = scenario.start.year();
    let mut payroll_state = PayrollState::new(current_tax_year);
    let mut tax_state = YearTaxAccumulator::new(current_tax_year);
    let mut prior_year_tax_states: HashMap<i32, YearTaxAccumulator> = HashMap::new();

    let mut event_mgr = EventManager::new(&scenario.events, base_seed);
    let mut policies: Vec<PolicyModel> = scenario.policies.clone();
    policies.sort_by_key(|p| p.priority);

    let mut policy_fire_counts: HashMap<String, HashMap<NaiveDate, i32>> = HashMap::new();
    for pol in &policies {
        if let Some(sched) = &pol.schedule {
            policy_fire_counts.insert(pol.name.clone(), build_fire_counts(sched, scenario.start, sim_end_date, None));
        }
    }

    let mut annual_contributions_ytd: HashMap<String, i64> = HashMap::new();
    let mut monthly_debt_payments_made: HashMap<String, i64> = HashMap::new();
    let mut goal_tracker = GoalTracker::new(&scenario.goals);
    let mut daily_expenses_history: Vec<i64> = Vec::with_capacity(total_days as usize);
    let mut prior_year_balances: HashMap<String, i64> = accounts_mgr.balances.clone();

    for day_index in 0..total_days {
        if let Some(flag) = cancel_flag {
            if flag.load(Ordering::Relaxed) {
                return Err(SimError::Cancelled);
            }
        }
        let current_date = scenario.start + Duration::days(i64::from(day_index));

        // Step 1: Macro & Tax Year Rollover
        if day_index > 0 && current_date.month() == 1 && current_date.day() == 1 {
            tax_state.ytd_ordinary_income_cents = payroll_state.ytd_taxable_ordinary_cents;
            tax_state.ytd_taxable_interest_cents = accounts_mgr.ytd_taxable_interest_cents;
            tax_state.ytd_taxable_ss_cents = 0;
            tax_state.ytd_qualified_dividends_cents = accounts_mgr.ytd_qualified_dividends_cents;
            tax_state.ytd_ltcg_cents = accounts_mgr.ytd_realized_cap_gains_cents;
            tax_state.ytd_529_non_qualified_earnings_cents = accounts_mgr.ytd_529_non_qualified_earnings_cents;
            tax_state.ytd_pretax_401k_cents = payroll_state.ytd_emp_401k_cents;
            tax_state.ytd_hsa_cents = payroll_state.ytd_hsa_cents;
            tax_state.ytd_fsa_cents = payroll_state.ytd_fsa_cents;
            tax_state.ytd_mortgage_interest_cents = accounts_mgr.ytd_mortgage_interest_cents;
            tax_state.ytd_property_tax_cents = accounts_mgr.ytd_property_tax_cents;
            tax_state.ytd_fed_withheld_cents = payroll_state.ytd_fed_withheld_cents;
            tax_state.ytd_state_withheld_cents = payroll_state.ytd_state_withheld_cents;
            tax_state.ytd_fica_wages_cents = payroll_state.ytd_fica_wages_cents;
            tax_state.ytd_fica_withheld_cents = payroll_state.ytd_fica_withheld_cents;

            let fsa_names: Vec<String> = accounts_mgr
                .configs
                .iter()
                .filter(|(_, c)| c.kind == "fsa")
                .map(|(k, _)| k.clone())
                .collect();
            for acc_name in fsa_names {
                let cur_b = accounts_mgr.balances.get(&acc_name).copied().unwrap_or(0);
                if cur_b > 64_000 {
                    let forfeited = cur_b - 64_000;
                    accounts_mgr.balances.insert(acc_name.clone(), 64_000);
                    ledger.append(current_date, "FSA Year-End Forfeiture", -forfeited, &acc_name, 64_000);
                }
            }

            let mut state_529_ded = 0;
            for (acc_name, &contrib) in &accounts_mgr.ytd_529_contributions_cents {
                if let Some(cfg) = accounts_mgr.configs.get(acc_name) {
                    if cfg.kind == "college_529" {
                        if let Some(lim) = cfg.state_tax_deduction_limit {
                            state_529_ded += contrib.min(py_round(lim * 100.0));
                        }
                    }
                }
            }
            tax_state.ytd_state_deductible_contributions_cents = state_529_ded;
            prior_year_tax_states.insert(current_tax_year, tax_state);

            current_tax_year = current_date.year();
            tax_state = YearTaxAccumulator::new(current_tax_year);
            payroll_state.reset_year(current_tax_year);
            accounts_mgr.ytd_taxable_interest_cents = 0;
            accounts_mgr.ytd_qualified_dividends_cents = 0;
            accounts_mgr.ytd_realized_cap_gains_cents = 0;
            accounts_mgr.ytd_mortgage_interest_cents = 0;
            accounts_mgr.ytd_property_tax_cents = 0;
            accounts_mgr.ytd_529_contributions_cents.clear();
            accounts_mgr.ytd_529_non_qualified_earnings_cents = 0;
            annual_contributions_ytd.clear();
        }
        macro_state.advance_day(current_date);

        // Step 2: Events & Shocks
        event_mgr.process_reversions(current_date, &mut scenario);
        event_mgr.process_daily_events(
            current_date,
            &mut scenario,
            &mut accounts_mgr,
            &mut payroll_state,
            &mut ledger,
            base_seed,
        );

        // Step 3: Payroll & RSUs
        for pc in &scenario.paychecks {
            if !pc.enabled {
                continue;
            }
            let pay_count = paycheck_fire_counts.get(&pc.name).and_then(|m| m.get(&current_date)).copied().unwrap_or(0);
            if pay_count > 0 {
                let rng = paycheck_rngs.get_mut(&pc.name).expect("paycheck rng");
                for _ in 0..pay_count {
                    process_paycheck(
                        pc,
                        current_date,
                        scenario.start,
                        &mut payroll_state,
                        &mut accounts_mgr.balances,
                        &mut ledger,
                        scenario.taxes.as_ref(),
                        Some(&macro_state),
                        rng,
                    );
                    for pol in &policies {
                        if !pol.enabled || pol.kind != "payday_skim" {
                            continue;
                        }
                        let pol_tag = if pol.trigger_tag.is_empty() { "payday" } else { &pol.trigger_tag };
                        if pc.tags.iter().any(|t| t == pol_tag) || pol_tag == "payday" {
                            let gross_est = resolve_annual_salary(pc, current_date, scenario.start);
                            let periods = infer_pay_periods(pc).max(1);
                            let inflow = py_round((gross_est / periods as f64) * 100.0);
                            apply_payday_skim(
                                pol,
                                inflow,
                                &mut accounts_mgr.balances,
                                &mut ledger,
                                current_date,
                                &scenario.accounts,
                                &mut annual_contributions_ytd,
                            );
                        }
                    }
                }
            }
            for bonus in &pc.bonuses {
                if bonus.enabled && should_fire(&bonus.schedule, current_date, scenario.start, Some(sim_end_date)) {
                    let mut b_rng = SimRng::derive(base_seed, "bonus", &format!("{}_{}", pc.name, bonus.name));
                    process_bonus(
                        bonus,
                        pc,
                        current_date,
                        scenario.start,
                        &mut payroll_state,
                        &mut accounts_mgr.balances,
                        &mut ledger,
                        scenario.taxes.as_ref(),
                        Some(&macro_state),
                        &mut b_rng,
                    );
                }
            }
            if let Some(espp) = &pc.espp {
                if espp.enabled {
                    let last_d = days_in_month(current_date.year(), current_date.month());
                    if espp.purchase_months.contains(&(current_date.month() as i32)) && current_date.day() == last_d {
                        process_espp_purchase(pc, current_date, &mut payroll_state, &mut accounts_mgr.balances, &mut ledger);
                    }
                }
            }
            if current_date.month() == 12 && current_date.day() == 31 {
                process_year_end_true_up(pc, current_date, &mut payroll_state, &mut accounts_mgr.balances, &mut ledger);
            }
        }
        for grant in &scenario.rsu_grants {
            if grant.enabled && should_fire(&grant.schedule, current_date, scenario.start, Some(sim_end_date)) {
                let mut r_rng = SimRng::derive(base_seed, "rsu", &grant.name);
                process_rsu_vest(
                    grant,
                    current_date,
                    scenario.start,
                    &mut payroll_state,
                    &mut accounts_mgr.balances,
                    &mut ledger,
                    &mut r_rng,
                    &mut accounts_mgr.cost_bases,
                );
            }
        }

        // Step 4: Social Security & Regular Income Flows
        if let Some(ss) = &scenario.social_security {
            if ss.enabled && current_date.day() == 3 && current_date >= ss.start_date {
                let prior_anniv = if (current_date.month(), current_date.day()) < (ss.start_date.month(), ss.start_date.day()) {
                    1
                } else {
                    0
                };
                let years_elapsed = (current_date.year() - ss.start_date.year() - prior_anniv).max(0);
                let cola_factor = (1.0 + ss.annual_cola).powi(years_elapsed);
                let benefit_cents = py_round(ss.monthly_benefit * cola_factor * 100.0);
                let target_acc = if ss.to_account.is_empty() { &default_account } else { &ss.to_account };
                if accounts_mgr.balances.contains_key(target_acc) {
                    accounts_mgr.record_deposit(target_acc, benefit_cents);
                    ledger.append_full(
                        current_date,
                        "Social Security Benefit",
                        benefit_cents,
                        target_acc,
                        accounts_mgr.balances[target_acc],
                        "income",
                        "income",
                    );
                    payroll_state.ytd_taxable_ordinary_cents += py_round(benefit_cents as f64 * ss.taxable_pct);
                }
            }
        }
        for flow in &scenario.flows {
            if !flow.enabled || flow.flow_type != "income" {
                continue;
            }
            let fire_count = flow_fire_counts.get(&flow.name).and_then(|m| m.get(&current_date)).copied().unwrap_or(0);
            if fire_count <= 0 {
                continue;
            }
            let rng = flow_rngs.get_mut(&flow.name).expect("flow rng");
            for _ in 0..fire_count {
                if let Some(sp) = flow.skip_prob {
                    if sp > 0.0 && rng.random_f64() < sp {
                        continue;
                    }
                }
                let prev_exec = last_executed_flow_cents.get(&flow.name).copied();
                let amount_cents = resolve_flow_amount_cents(
                    flow,
                    current_date,
                    scenario.start,
                    rng,
                    prev_exec,
                    Some(&accounts_mgr.balances),
                    macro_state.inflation_index,
                );
                last_executed_flow_cents.insert(flow.name.clone(), amount_cents);
                let target_acc = flow.to_account.as_deref().unwrap_or(&default_account);
                if !accounts_mgr.balances.contains_key(target_acc) {
                    continue;
                }
                accounts_mgr.record_deposit(target_acc, amount_cents);
                let cat = flow.category.as_deref().unwrap_or("income");
                ledger.append_full(current_date, &flow.name, amount_cents, target_acc, accounts_mgr.balances[target_acc], cat, "flow");
                for pol in &policies {
                    if !pol.enabled || pol.kind != "payday_skim" {
                        continue;
                    }
                    let pol_tag = if pol.trigger_tag.is_empty() { "payday" } else { &pol.trigger_tag };
                    if flow.tags.iter().any(|t| t == pol_tag) {
                        apply_payday_skim(
                            pol,
                            amount_cents,
                            &mut accounts_mgr.balances,
                            &mut ledger,
                            current_date,
                            &scenario.accounts,
                            &mut annual_contributions_ytd,
                        );
                    }
                }
            }
        }

        // Step 5: April 15 Tax True-Up
        if let Some(taxes) = &scenario.taxes {
            if taxes.enabled && taxes.april_true_up {
                let base_tax_day = NaiveDate::from_ymd_opt(current_date.year(), 4, 15).expect("april 15");
                let shifted_tax_day = shift_date(base_tax_day, "after", true);
                if current_date == shifted_tax_day {
                    if let Some(prior_state) = prior_year_tax_states.get(&(current_date.year() - 1)) {
                        let (_, _, settlement) = compute_april_settlement_cents(prior_state, taxes, macro_state.inflation_index);
                        let settle_acc = if taxes.settlement_account.is_empty() { &default_account } else { &taxes.settlement_account };
                        if settlement > 0 {
                            let next_b = accounts_mgr.balances.get(settle_acc).copied().unwrap_or(0) - settlement;
                            accounts_mgr.balances.insert(settle_acc.to_string(), next_b);
                            ledger.append_full(current_date, "Annual Tax True-Up Owed", -settlement, settle_acc, next_b, "taxes", "tax");
                        } else if settlement < 0 {
                            let refund = -settlement;
                            let next_b = accounts_mgr.balances.get(settle_acc).copied().unwrap_or(0) + refund;
                            accounts_mgr.balances.insert(settle_acc.to_string(), next_b);
                            ledger.append_full(current_date, "Annual Tax Refund", refund, settle_acc, next_b, "taxes", "tax");
                        }
                    }
                }
            }
        }

        // Step 6: Loan Accrual & Payments
        accounts_mgr.accrue_daily_liabilities(current_date);
        let loan_names: Vec<String> = scenario
            .accounts
            .iter()
            .filter(|(_, c)| is_loan_kind(&c.kind))
            .map(|(n, _)| n.clone())
            .collect();
        for loan_name in loan_names {
            let funding_acc = scenario.accounts[&loan_name]
                .payment_from_account
                .clone()
                .unwrap_or_else(|| default_account.clone());
            for pol in &policies {
                if pol.enabled && pol.kind == "shortfall_cover" && pol.to_account.as_deref() == Some(funding_acc.as_str()) {
                    let target_pi = accounts_mgr.scheduled_pi_cents.get(&loan_name).copied().unwrap_or(0);
                    let min_cover = py_round(pol.minimum_balance * 100.0);
                    apply_shortfall_cover(
                        &funding_acc,
                        target_pi,
                        &pol.from_accounts,
                        &mut accounts_mgr.balances,
                        &mut ledger,
                        current_date,
                        min_cover,
                    );
                }
            }
            accounts_mgr.process_loan_payment(&loan_name, current_date, &mut ledger);
        }

        // Step 7: Expense Flows
        let mut day_expense_cents = 0;
        for flow in &scenario.flows {
            if !flow.enabled || flow.flow_type != "expense" {
                continue;
            }
            let fire_count = flow_fire_counts.get(&flow.name).and_then(|m| m.get(&current_date)).copied().unwrap_or(0);
            if fire_count <= 0 {
                continue;
            }
            let rng = flow_rngs.get_mut(&flow.name).expect("flow rng");
            for _ in 0..fire_count {
                if let Some(sp) = flow.skip_prob {
                    if sp > 0.0 && rng.random_f64() < sp {
                        continue;
                    }
                }
                let prev_exec = last_executed_flow_cents.get(&flow.name).copied();
                let amount_cents = resolve_flow_amount_cents(
                    flow,
                    current_date,
                    scenario.start,
                    rng,
                    prev_exec,
                    Some(&accounts_mgr.balances),
                    macro_state.inflation_index,
                );
                last_executed_flow_cents.insert(flow.name.clone(), amount_cents);
                let acc_name = flow.from_account.as_deref().unwrap_or(&default_account);
                if !accounts_mgr.balances.contains_key(acc_name) {
                    continue;
                }
                let acc_cfg = scenario.accounts[acc_name].clone();
                if acc_cfg.kind == "credit_card" {
                    if accounts_mgr.charge_credit_card(acc_name, amount_cents, flow.category.as_deref()) {
                        let cat = flow.category.as_deref().unwrap_or("expense");
                        ledger.append_full(current_date, &flow.name, -amount_cents, acc_name, accounts_mgr.balances[acc_name], cat, "flow");
                        day_expense_cents += amount_cents;
                    }
                    continue;
                }
                for rule in &scenario.auto_transfers {
                    if rule.to_account != acc_name || !accounts_mgr.balances.contains_key(&rule.from_account) {
                        continue;
                    }
                    let min_b = py_round(rule.minimum_balance * 100.0);
                    let proj = accounts_mgr.balances[acc_name] - amount_cents;
                    let needed = (min_b - proj).max(0);
                    let transfer = needed.min(accounts_mgr.balances[&rule.from_account].max(0));
                    if transfer > 0 {
                        let next_src = accounts_mgr.balances[&rule.from_account] - transfer;
                        let next_dst = accounts_mgr.balances[acc_name] + transfer;
                        accounts_mgr.balances.insert(rule.from_account.clone(), next_src);
                        accounts_mgr.balances.insert(acc_name.to_string(), next_dst);
                        let tname = format!("Automatic transfer: {} to {acc_name}", rule.from_account);
                        ledger.append_full(current_date, &tname, -transfer, &rule.from_account, next_src, "uncategorized", "transfer");
                        ledger.append_full(current_date, &tname, transfer, acc_name, next_dst, "uncategorized", "transfer");
                    }
                }
                for pol in &policies {
                    if pol.enabled && pol.kind == "shortfall_cover" && pol.to_account.as_deref() == Some(acc_name) {
                        let min_cover = py_round(pol.minimum_balance * 100.0);
                        apply_shortfall_cover(
                            acc_name,
                            amount_cents,
                            &pol.from_accounts,
                            &mut accounts_mgr.balances,
                            &mut ledger,
                            current_date,
                            min_cover,
                        );
                    }
                }
                if let Some(od_lim) = acc_cfg.overdraft_limit {
                    let lim_cents = py_round(od_lim * 100.0);
                    if (accounts_mgr.balances[acc_name] - amount_cents) < -lim_cents {
                        accounts_mgr.declined_tx_count += 1;
                        continue;
                    }
                }
                let cat = flow.category.as_deref().unwrap_or("");
                accounts_mgr.record_withdrawal(acc_name, amount_cents, cat, &flow.tags);
                day_expense_cents += amount_cents;
                let led_cat = flow.category.as_deref().unwrap_or("expense");
                ledger.append_full(current_date, &flow.name, -amount_cents, acc_name, accounts_mgr.balances[acc_name], led_cat, "flow");

                if accounts_mgr.balances[acc_name] < 0 {
                    if let Some(od_fee) = acc_cfg.overdraft_fee.filter(|&f| f > 0.0) {
                        let fee_cnt = accounts_mgr.overdraft_fee_count_today.get(acc_name).copied().unwrap_or(0);
                        if fee_cnt < acc_cfg.max_overdraft_fees_per_day {
                            let fee_cents = py_round(od_fee * 100.0);
                            let next_b = accounts_mgr.balances[acc_name] - fee_cents;
                            accounts_mgr.balances.insert(acc_name.to_string(), next_b);
                            accounts_mgr.total_overdraft_fees_cents += fee_cents;
                            accounts_mgr.overdraft_fee_count_today.insert(acc_name.to_string(), fee_cnt + 1);
                            ledger.append_full(current_date, &format!("{} Overdraft Fee", flow.name), -fee_cents, acc_name, next_b, "fees", "fee");
                        }
                    }
                }
            }
        }
        daily_expenses_history.push(day_expense_cents);

        // Step 8: Transfers
        for flow in &scenario.flows {
            if !flow.enabled || flow.flow_type != "transfer" {
                continue;
            }
            let fire_count = flow_fire_counts.get(&flow.name).and_then(|m| m.get(&current_date)).copied().unwrap_or(0);
            if fire_count <= 0 {
                continue;
            }
            let rng = flow_rngs.get_mut(&flow.name).expect("flow rng");
            for _ in 0..fire_count {
                if let Some(sp) = flow.skip_prob {
                    if sp > 0.0 && rng.random_f64() < sp {
                        continue;
                    }
                }
                let prev_exec = last_executed_flow_cents.get(&flow.name).copied();
                let amount_cents = resolve_flow_amount_cents(
                    flow,
                    current_date,
                    scenario.start,
                    rng,
                    prev_exec,
                    Some(&accounts_mgr.balances),
                    macro_state.inflation_index,
                );
                last_executed_flow_cents.insert(flow.name.clone(), amount_cents);
                let src_acc = flow.from_account.as_deref().unwrap_or(&default_account);
                let dst_acc = flow.to_account.as_deref().unwrap_or(&default_account);
                if !accounts_mgr.balances.contains_key(src_acc) || !accounts_mgr.balances.contains_key(dst_acc) {
                    continue;
                }
                let src_cfg = scenario.accounts.get(src_acc).cloned();
                if let Some(lim) = src_cfg.as_ref().and_then(|c| c.overdraft_limit) {
                    if (accounts_mgr.balances[src_acc] - amount_cents) < -py_round(lim * 100.0) {
                        continue;
                    }
                }
                let allowed = if let Some(cap_lim) = scenario.accounts.get(dst_acc).and_then(|c| c.annual_contribution_limit) {
                    let cap_c = py_round(cap_lim * 100.0);
                    let used = annual_contributions_ytd.get(dst_acc).copied().unwrap_or(0);
                    amount_cents.min((cap_c - used).max(0))
                } else {
                    amount_cents
                };
                if allowed <= 0 {
                    continue;
                }
                accounts_mgr.record_withdrawal(src_acc, allowed, flow.category.as_deref().unwrap_or(""), &flow.tags);
                accounts_mgr.record_deposit(dst_acc, allowed);
                *annual_contributions_ytd.entry(dst_acc.to_string()).or_insert(0) += allowed;
                let cat = flow.category.as_deref().unwrap_or("transfer");
                ledger.append_full(current_date, &flow.name, -allowed, src_acc, accounts_mgr.balances[src_acc], cat, "transfer");
                ledger.append_full(current_date, &flow.name, allowed, dst_acc, accounts_mgr.balances[dst_acc], cat, "transfer");

                if accounts_mgr.balances[src_acc] < 0 {
                    if let Some(fee) = src_cfg.as_ref().and_then(|c| c.overdraft_fee).filter(|&f| f > 0.0) {
                        let fee_cents = py_round(fee * 100.0);
                        let next_b = accounts_mgr.balances[src_acc] - fee_cents;
                        accounts_mgr.balances.insert(src_acc.to_string(), next_b);
                        ledger.append_full(current_date, &format!("{} Overdraft Fee", flow.name), -fee_cents, src_acc, next_b, "fees", "fee");
                    }
                }
                if flow.employer_match_multiplier > 0.0 {
                    let raw_match = py_round(allowed as f64 * flow.employer_match_multiplier);
                    let match_cents = flow.employer_match_cap_per_event.map_or(raw_match, |cap| raw_match.min(py_round(cap * 100.0)));
                    if match_cents > 0 {
                        accounts_mgr.record_deposit(dst_acc, match_cents);
                        ledger.append_full(
                            current_date,
                            &format!("{} Employer Match", flow.name),
                            match_cents,
                            dst_acc,
                            accounts_mgr.balances[dst_acc],
                            "income",
                            "match",
                        );
                    }
                }
            }
        }

        // Step 9: Credit Cards
        let card_names: Vec<String> = scenario
            .accounts
            .iter()
            .filter(|(_, c)| c.kind == "credit_card")
            .map(|(n, _)| n.clone())
            .collect();
        for card_name in card_names {
            if let Some(autopay) = &scenario.accounts[&card_name].autopay {
                if autopay.enabled {
                    let src = &autopay.from_account;
                    for pol in &policies {
                        if pol.enabled && pol.kind == "shortfall_cover" && pol.to_account.as_deref() == Some(src.as_str()) {
                            let stmt_due = accounts_mgr.remaining_statement_due_cents.get(&card_name).copied().unwrap_or(0);
                            let min_cov = py_round(pol.minimum_balance * 100.0);
                            apply_shortfall_cover(
                                src,
                                stmt_due,
                                &pol.from_accounts,
                                &mut accounts_mgr.balances,
                                &mut ledger,
                                current_date,
                                min_cov,
                            );
                        }
                    }
                }
            }
            accounts_mgr.process_credit_card_due_date(&card_name, current_date, &mut ledger);
            accounts_mgr.process_credit_card_statement(&card_name, current_date, &mut ledger);
        }

        // Step 10: Policies
        if current_date.day() == 1 {
            monthly_debt_payments_made.clear();
        }
        let trailing_expense = calc_trailing_90d_expense(&daily_expenses_history);
        for pol in &policies {
            if !pol.enabled {
                continue;
            }
            if pol.start.map_or(false, |s| current_date < s) || pol.end.map_or(false, |e| current_date > e) {
                continue;
            }
            if pol.schedule.is_some() {
                let cnt = policy_fire_counts.get(&pol.name).and_then(|m| m.get(&current_date)).copied().unwrap_or(0);
                if cnt <= 0 {
                    continue;
                }
            }
            match pol.kind.as_str() {
                "debt_payoff" => {
                    apply_debt_payoff(pol, &mut accounts_mgr.balances, &mut ledger, current_date, &scenario.accounts, &mut monthly_debt_payments_made);
                }
                "emergency_fund_target" => {
                    apply_emergency_fund_target(pol, &mut accounts_mgr.balances, &mut ledger, current_date, trailing_expense);
                }
                "excess_sweep" => {
                    apply_excess_sweep(pol, &mut accounts_mgr.balances, &mut ledger, current_date, &scenario.accounts, &mut annual_contributions_ytd);
                }
                "portfolio_rebalance" => {
                    apply_portfolio_rebalance(pol, &mut accounts_mgr, &mut ledger, current_date);
                }
                "retirement_drawdown" => {
                    apply_retirement_drawdown(pol, &mut accounts_mgr.balances, &mut ledger, current_date, &mut payroll_state);
                }
                "roth_conversion_ladder" => {
                    apply_roth_conversion_ladder(pol, &mut accounts_mgr, &mut ledger, current_date, &mut payroll_state);
                }
                "mega_backdoor_roth" => {
                    apply_mega_backdoor_roth(pol, &mut accounts_mgr.balances, &mut ledger, current_date, &mut annual_contributions_ytd);
                }
                "sinking_fund" => {
                    apply_sinking_fund(pol, &mut accounts_mgr.balances, &mut ledger, current_date, &scenario.flows);
                }
                _ => {}
            }
        }

        // Step 11: Investment Returns & Savings Interest
        accounts_mgr.process_investment_returns_and_savings(current_date, &mut ledger);

        // Optional RMD on Dec 1
        if current_date.month() == 12 && current_date.day() == 1 && scenario.rmd_enabled {
            if let Some(bd) = scenario.birth_date {
                let age = current_date.year() - bd.year();
                if age >= get_rmd_age(bd.year()) {
                    let target_acc = scenario.rmd_target_account.clone();
                    let rmd_accs: Vec<String> = scenario
                        .accounts
                        .iter()
                        .filter(|(_, c)| matches!(c.kind.as_str(), "traditional_401k" | "traditional_ira"))
                        .map(|(n, _)| n.clone())
                        .collect();
                    for acc_name in rmd_accs {
                        let prior_b = prior_year_balances.get(&acc_name).copied().unwrap_or(0);
                        if prior_b > 0 {
                            let rmd_cents = compute_rmd_cents(age, bd.year(), prior_b);
                            let cur_b = accounts_mgr.balances.get(&acc_name).copied().unwrap_or(0);
                            let withdraw = rmd_cents.min(cur_b.max(0));
                            if withdraw > 0 {
                                let next_src = cur_b - withdraw;
                                let next_dst = accounts_mgr.balances.get(&target_acc).copied().unwrap_or(0) + withdraw;
                                accounts_mgr.balances.insert(acc_name.clone(), next_src);
                                accounts_mgr.balances.insert(target_acc.clone(), next_dst);
                                payroll_state.ytd_taxable_ordinary_cents += withdraw;
                                ledger.append_full(current_date, &format!("RMD from {acc_name}"), -withdraw, &acc_name, next_src, "rmd", "rmd");
                                ledger.append_full(current_date, &format!("RMD into {target_acc}"), withdraw, &target_acc, next_dst, "rmd", "rmd");
                            }
                        }
                    }
                }
            }
        }

        // Step 12: Snapshot & Goals
        for val in accounts_mgr.overdraft_fee_count_today.values_mut() {
            *val = 0;
        }
        let pos_bal: i64 = accounts_mgr.balances.values().copied().filter(|&b| b > 0).sum();
        let asset_sum: i64 = accounts_mgr.asset_values_cents.values().copied().sum();
        let total_assets = pos_bal + asset_sum;
        let total_debt: i64 = accounts_mgr.balances.values().copied().filter(|&b| b < 0).map(|b| -b).sum();
        let total_nw = total_assets - total_debt;

        let liquid_pos: i64 = scenario
            .accounts
            .iter()
            .filter(|(_, c)| matches!(c.kind.as_str(), "checking" | "savings" | "hysa" | "cd"))
            .filter_map(|(n, _)| accounts_mgr.balances.get(n).copied())
            .filter(|&b| b > 0)
            .sum();
        let liquid_debt: i64 = scenario
            .accounts
            .iter()
            .filter(|(_, c)| is_liability_kind(&c.kind))
            .filter_map(|(n, _)| accounts_mgr.balances.get(n).copied())
            .filter(|&b| b < 0)
            .map(|b| -b)
            .sum();
        let liquid_cents = liquid_pos - liquid_debt;

        let mut acc_snap = IndexMap::with_capacity(accounts_mgr.balances.len());
        for acc_name in scenario.accounts.keys() {
            if let Some(&b) = accounts_mgr.balances.get(acc_name) {
                acc_snap.insert(acc_name.clone(), crate::py_round_dp(b as f64 / 100.0, 2));
            }
        }
        ledger.daily_records.push(DailyRecord {
            date: current_date,
            total_net_worth: crate::py_round_dp(total_nw as f64 / 100.0, 2),
            liquid_net_worth: crate::py_round_dp(liquid_cents as f64 / 100.0, 2),
            vested_net_worth: crate::py_round_dp(total_nw as f64 / 100.0, 2),
            total_assets: crate::py_round_dp(total_assets as f64 / 100.0, 2),
            total_debt: crate::py_round_dp(total_debt as f64 / 100.0, 2),
            accounts: acc_snap,
        });

        let invested_dollars = scenario
            .accounts
            .iter()
            .filter(|(_, c)| is_investment_kind(&c.kind))
            .filter_map(|(n, _)| accounts_mgr.balances.get(n).copied())
            .filter(|&b| b > 0)
            .sum::<i64>() as f64
            / 100.0;
        let annual_exp = calc_trailing_90d_expense(&daily_expenses_history) * 365.25;
        goal_tracker.evaluate_daily(
            current_date,
            scenario.start,
            &accounts_mgr.balances,
            total_nw as f64 / 100.0,
            liquid_cents as f64 / 100.0,
            invested_dollars,
            annual_exp,
            &scenario.accounts,
        );
        ledger.inflation_indices.insert(current_date, macro_state.inflation_index);

        if current_date.month() == 12 && current_date.day() == 31 {
            for acc_name in scenario.accounts.keys() {
                prior_year_balances.insert(acc_name.clone(), accounts_mgr.balances.get(acc_name).copied().unwrap_or(0));
            }
        }
    }

    ledger.goal_results = goal_tracker.results;
    if compute_metrics {
        ledger.metrics = compute_summary(&scenario, &ledger);
    }
    Ok(ledger)
}

fn calc_trailing_90d_expense(history: &[i64]) -> f64 {
    if history.is_empty() {
        return 0.0;
    }
    let start = history.len().saturating_sub(90);
    let slice = &history[start..];
    let total: i64 = slice.iter().copied().sum();
    total as f64 / (100.0 * slice.len().max(1) as f64)
}
