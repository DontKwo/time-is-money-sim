use chrono::{Datelike, NaiveDate};
use std::collections::{HashMap, HashSet};

use crate::accounts::{is_liability_kind, is_loan_kind, AccountManager};
use crate::amounts::get_amount_cents;
use crate::ledger::Ledger;
use crate::payroll::PayrollState;
use crate::py_round;
use crate::rng::SimRng;
use crate::types::{AmountModel, EventModel, ScenarioModel};

#[derive(Debug, Clone)]
enum ReversionOp {
    EnableFlows(Vec<String>),
    DisableFlows(Vec<String>),
    EnablePaychecks(Vec<String>),
    DisablePaychecks(Vec<String>),
    RestoreFlowAmount(String, AmountModel),
}

/// Manages one-time life events, temporary window reversions, and Poisson shocks.
#[derive(Debug, Clone)]
pub struct EventManager {
    pub event_rngs: HashMap<String, SimRng>,
    pub executed_one_time: HashSet<usize>,
    scheduled_reversions: Vec<(NaiveDate, ReversionOp)>,
    last_shock_date: HashMap<String, NaiveDate>,
    ytd_shock_oop: HashMap<String, (i32, i64)>,
}

impl EventManager {
    pub fn new(events: &[EventModel], base_seed: u64) -> Self {
        let mut event_rngs = HashMap::new();
        for ev in events {
            event_rngs.insert(ev.name.clone(), SimRng::derive(base_seed, "event", &ev.name));
        }
        Self {
            event_rngs,
            executed_one_time: HashSet::new(),
            scheduled_reversions: Vec::new(),
            last_shock_date: HashMap::new(),
            ytd_shock_oop: HashMap::new(),
        }
    }

    pub fn process_reversions(&mut self, current_date: NaiveDate, scenario: &mut ScenarioModel) {
        let mut remaining = Vec::new();
        let ops = std::mem::take(&mut self.scheduled_reversions);
        for (rev_date, op) in ops {
            if current_date < rev_date {
                remaining.push((rev_date, op));
                continue;
            }
            match op {
                ReversionOp::EnableFlows(names) => {
                    for f in &mut scenario.flows {
                        if names.contains(&f.name) {
                            f.enabled = true;
                        }
                    }
                }
                ReversionOp::DisableFlows(names) => {
                    for f in &mut scenario.flows {
                        if names.contains(&f.name) {
                            f.enabled = false;
                        }
                    }
                }
                ReversionOp::EnablePaychecks(names) => {
                    for pc in &mut scenario.paychecks {
                        if names.contains(&pc.name) {
                            pc.enabled = true;
                        }
                    }
                }
                ReversionOp::DisablePaychecks(names) => {
                    for pc in &mut scenario.paychecks {
                        if names.contains(&pc.name) {
                            pc.enabled = false;
                        }
                    }
                }
                ReversionOp::RestoreFlowAmount(fname, old_amt) => {
                    for f in &mut scenario.flows {
                        if f.name == fname {
                            f.amount = old_amt.clone();
                        }
                    }
                }
            }
        }
        self.scheduled_reversions = remaining;
    }

    pub fn process_daily_events(
        &mut self,
        current_date: NaiveDate,
        scenario: &mut ScenarioModel,
        accounts_mgr: &mut AccountManager,
        payroll_state: &mut PayrollState,
        ledger: &mut Ledger,
        base_seed: u64,
    ) {
        let num_events = scenario.events.len();
        for idx in 0..num_events {
            let ev = scenario.events[idx].clone();
            if !ev.enabled {
                continue;
            }
            if let Some(ev_date) = ev.date {
                if ev.poisson_per_year.is_none() && current_date == ev_date && !self.executed_one_time.contains(&idx) {
                    self.executed_one_time.insert(idx);
                    self.execute_one_time_event(&ev, current_date, scenario, accounts_mgr, payroll_state, ledger, base_seed);
                }
            }
            if let Some(rate_per_year) = ev.poisson_per_year {
                let in_start = ev.start.map_or(true, |s| current_date >= s);
                let in_end = ev.end.map_or(true, |e| current_date <= e);
                if !in_start || !in_end || rate_per_year <= 0.0 {
                    continue;
                }
                if ev.cooldown_days > 0 {
                    if let Some(last_d) = self.last_shock_date.get(&ev.name) {
                        if (current_date - *last_d).num_days() < i64::from(ev.cooldown_days) {
                            continue;
                        }
                    }
                }
                let prob_today = 1.0 - (-rate_per_year / 365.25).exp();
                let rng = self.event_rngs.get_mut(&ev.name).expect("event rng");
                if rng.uniform(0.0, 1.0) < prob_today {
                    self.last_shock_date.insert(ev.name.clone(), current_date);
                    let mut amount_cents = ev.amount.as_ref().map_or(0, |a| get_amount_cents(a, rng));
                    if ev.event_type == "expense" && ev.insurance_deductible.is_some() {
                        let year_entry = self.ytd_shock_oop.entry(ev.name.clone()).or_insert((current_date.year(), 0));
                        if year_entry.0 != current_date.year() {
                            *year_entry = (current_date.year(), 0);
                        }
                        let ytd_paid = year_entry.1;
                        let ded_cents = py_round(ev.insurance_deductible.unwrap_or(0.0) * 100.0);
                        let ded_rem = (ded_cents - ytd_paid).max(0);
                        let user_oop = if amount_cents <= ded_rem {
                            amount_cents
                        } else {
                            let rem_after_ded = amount_cents - ded_rem;
                            ded_rem + py_round(rem_after_ded as f64 * ev.insurance_coinsurance_pct)
                        };
                        amount_cents = if let Some(oop_max) = ev.insurance_oop_max {
                            let max_cents = py_round(oop_max * 100.0);
                            let room = (max_cents - ytd_paid).max(0);
                            user_oop.min(room)
                        } else {
                            user_oop
                        };
                        year_entry.1 = ytd_paid + amount_cents;
                    }
                    let acc = ev.account.as_deref().unwrap_or("checking");
                    let next_bal = if ev.event_type == "income" {
                        let b = accounts_mgr.balances.get(acc).copied().unwrap_or(0) + amount_cents;
                        accounts_mgr.balances.insert(acc.to_string(), b);
                        ledger.append_full(current_date, &ev.name, amount_cents, acc, b, &ev.category, "shock");
                        b
                    } else {
                        let b = accounts_mgr.balances.get(acc).copied().unwrap_or(0) - amount_cents;
                        accounts_mgr.balances.insert(acc.to_string(), b);
                        ledger.append_full(current_date, &ev.name, -amount_cents, acc, b, &ev.category, "shock");
                        b
                    };
                    let _ = next_bal;
                }
            }
        }
    }

    fn execute_one_time_event(
        &mut self,
        ev: &EventModel,
        current_date: NaiveDate,
        scenario: &mut ScenarioModel,
        accounts_mgr: &mut AccountManager,
        payroll_state: &mut PayrollState,
        ledger: &mut Ledger,
        base_seed: u64,
    ) {
        if !ev.enable_flows.is_empty() {
            for f in &mut scenario.flows {
                if ev.enable_flows.contains(&f.name) {
                    f.enabled = true;
                }
            }
            if let Some(end_d) = ev.end_date {
                self.scheduled_reversions.push((end_d, ReversionOp::DisableFlows(ev.enable_flows.clone())));
            }
        }
        if !ev.disable_flows.is_empty() {
            for f in &mut scenario.flows {
                if ev.disable_flows.contains(&f.name) {
                    f.enabled = false;
                }
            }
            if let Some(end_d) = ev.end_date {
                self.scheduled_reversions.push((end_d, ReversionOp::EnableFlows(ev.disable_flows.clone())));
            }
        }
        if !ev.enable_paychecks.is_empty() {
            for pc in &mut scenario.paychecks {
                if ev.enable_paychecks.contains(&pc.name) {
                    pc.enabled = true;
                }
            }
            if let Some(end_d) = ev.end_date {
                self.scheduled_reversions.push((end_d, ReversionOp::DisablePaychecks(ev.enable_paychecks.clone())));
            }
        }
        if !ev.disable_paychecks.is_empty() {
            for pc in &mut scenario.paychecks {
                if ev.disable_paychecks.contains(&pc.name) {
                    pc.enabled = false;
                }
            }
            if let Some(end_d) = ev.end_date {
                self.scheduled_reversions.push((end_d, ReversionOp::EnablePaychecks(ev.disable_paychecks.clone())));
            }
        }
        if let Some(job_name) = &ev.terminate_job {
            for pc in &mut scenario.paychecks {
                if pc.name == *job_name {
                    pc.enabled = false;
                    let unvested = payroll_state.unvested_match_by_job_cents.get(job_name).copied().unwrap_or(0);
                    if unvested > 0 {
                        if let Some(match_acc) = pc.retirement_401k.as_ref().and_then(|r| r.employer_match.as_ref()).map(|m| &m.to_account) {
                            let cur_b = accounts_mgr.balances.get(match_acc).copied().unwrap_or(0);
                            let forfeit = unvested.min(cur_b.max(0));
                            if forfeit > 0 {
                                let next_b = cur_b - forfeit;
                                accounts_mgr.balances.insert(match_acc.clone(), next_b);
                                ledger.append_full(
                                    current_date,
                                    &format!("{job_name} Unvested Match Forfeiture"),
                                    -forfeit,
                                    match_acc,
                                    next_b,
                                    "forfeiture",
                                    "forfeiture",
                                );
                            }
                        }
                        payroll_state.unvested_match_by_job_cents.insert(job_name.clone(), 0);
                    }
                }
            }
        }
        for (flow_name, new_amt) in &ev.set_flow_amount {
            for f in &mut scenario.flows {
                if f.name == *flow_name {
                    if let Some(end_d) = ev.end_date {
                        self.scheduled_reversions.push((end_d, ReversionOp::RestoreFlowAmount(flow_name.clone(), f.amount.clone())));
                    }
                    f.amount = new_amt.clone();
                }
            }
        }

        if let Some(refi) = &ev.refinance_loan {
            let loan_acc = &refi.loan_account;
            if let Some(cfg) = scenario.accounts.get_mut(loan_acc) {
                cfg.apr = refi.new_apr;
                cfg.term_months = Some(refi.new_term_months);
                cfg.monthly_payment = None;
                let owed_cents = (-accounts_mgr.balances.get(loan_acc).copied().unwrap_or(0)).max(0);
                let new_pi = AccountManager::calc_scheduled_pi(cfg, owed_cents);
                accounts_mgr.configs.insert(loan_acc.clone(), cfg.clone());
                accounts_mgr.scheduled_pi_cents.insert(loan_acc.clone(), new_pi);
                accounts_mgr.initial_principals.insert(loan_acc.clone(), owed_cents);
                if refi.closing_cost > 0.0 {
                    let cc_cents = py_round(refi.closing_cost * 100.0);
                    let src = &refi.closing_cost_from_account;
                    let next_b = accounts_mgr.balances.get(src).copied().unwrap_or(0) - cc_cents;
                    accounts_mgr.balances.insert(src.clone(), next_b);
                    ledger.append_full(current_date, &format!("{} Closing Costs", ev.name), -cc_cents, src, next_b, "housing", "fee");
                }
            }
        }

        if let Some(otf) = &ev.one_time_flow {
            let rng = self.event_rngs.get_mut(&ev.name).expect("event rng");
            let amount_cents = get_amount_cents(&otf.amount, rng);
            let tx_name = otf.name.as_deref().unwrap_or(&ev.name);
            if otf.charge_type == "income" {
                let to_acc = otf.to_account.as_deref().unwrap_or("checking");
                let next_b = accounts_mgr.balances.get(to_acc).copied().unwrap_or(0) + amount_cents;
                accounts_mgr.balances.insert(to_acc.to_string(), next_b);
                ledger.append_full(current_date, tx_name, amount_cents, to_acc, next_b, &otf.category, "event");
            } else if otf.charge_type == "expense" {
                let from_acc = otf.from_account.as_deref().unwrap_or("checking");
                let next_b = accounts_mgr.balances.get(from_acc).copied().unwrap_or(0) - amount_cents;
                accounts_mgr.balances.insert(from_acc.to_string(), next_b);
                ledger.append_full(current_date, tx_name, -amount_cents, from_acc, next_b, &otf.category, "event");
            } else if otf.charge_type == "transfer" {
                let from_acc = otf.from_account.as_deref().unwrap_or("checking");
                let to_acc = otf.to_account.as_deref().unwrap_or("savings");
                let next_from = accounts_mgr.balances.get(from_acc).copied().unwrap_or(0) - amount_cents;
                let next_to = accounts_mgr.balances.get(to_acc).copied().unwrap_or(0) + amount_cents;
                accounts_mgr.balances.insert(from_acc.to_string(), next_from);
                accounts_mgr.balances.insert(to_acc.to_string(), next_to);
                ledger.append_full(current_date, tx_name, -amount_cents, from_acc, next_from, &otf.category, "transfer");
                ledger.append_full(current_date, tx_name, amount_cents, to_acc, next_to, &otf.category, "transfer");
            }
        }

        for (acc_name, acc_cfg) in &ev.open_account {
            scenario.accounts.insert(acc_name.clone(), acc_cfg.clone());
            accounts_mgr.init_single_account(acc_name, acc_cfg, base_seed);
            let _ = (is_liability_kind(&acc_cfg.kind), is_loan_kind(&acc_cfg.kind));
        }
    }
}
