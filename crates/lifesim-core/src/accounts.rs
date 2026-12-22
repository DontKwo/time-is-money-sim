use chrono::{Datelike, NaiveDate};
use indexmap::IndexMap;
use std::collections::HashMap;

use crate::ledger::Ledger;
use crate::py_round;
use crate::rng::SimRng;
use crate::schedule::resolve_day_of_month;
use crate::types::{AccountModel, IntOrStr};

pub fn is_liability_kind(kind: &str) -> bool {
    matches!(kind, "credit_card" | "loan" | "mortgage" | "student_loan" | "auto_loan")
}

pub fn is_investment_kind(kind: &str) -> bool {
    matches!(
        kind,
        "investment" | "traditional_401k" | "roth_401k" | "traditional_ira" | "roth_ira" | "hsa" | "529" | "college_529"
    )
}

pub fn is_loan_kind(kind: &str) -> bool {
    matches!(kind, "loan" | "mortgage" | "student_loan" | "auto_loan")
}

fn days_in_month(year: i32, month: u32) -> u32 {
    let next = if month == 12 {
        NaiveDate::from_ymd_opt(year + 1, 1, 1)
    } else {
        NaiveDate::from_ymd_opt(year, month + 1, 1)
    }
    .expect("valid month");
    let first = NaiveDate::from_ymd_opt(year, month, 1).expect("valid day");
    (next - first).num_days() as u32
}

/// Runtime account balances, credit card cycles, loan amortization, and returns state.
#[derive(Debug, Clone)]
pub struct AccountManager {
    pub configs: IndexMap<String, AccountModel>,
    pub balances: HashMap<String, i64>,
    pub initial_principals: HashMap<String, i64>,
    pub cost_bases: HashMap<String, i64>,
    pub growth_remainders: HashMap<String, f64>,
    pub monthly_unposted_interest: HashMap<String, f64>,
    pub account_rngs: HashMap<String, SimRng>,
    pub overdraft_fee_count_today: HashMap<String, i32>,
    pub roth_conversion_seasoning: Vec<(NaiveDate, i64)>,

    pub in_grace_period: HashMap<String, bool>,
    pub unposted_card_interest: HashMap<String, f64>,
    pub unredeemed_rewards: HashMap<String, i64>,
    pub reward_remainders: HashMap<String, f64>,
    pub statement_balance_cents: HashMap<String, i64>,
    pub remaining_statement_due_cents: HashMap<String, i64>,
    pub payments_since_statement_cents: HashMap<String, i64>,
    pub minimum_due_cents: HashMap<String, i64>,

    pub unposted_loan_interest: HashMap<String, f64>,
    pub scheduled_pi_cents: HashMap<String, i64>,
    pub asset_values_cents: HashMap<String, i64>,

    pub declined_tx_count: i64,
    pub total_overdraft_fees_cents: i64,
    pub total_late_fees_cents: i64,
    pub total_interest_paid_cents: i64,
    pub ytd_mortgage_interest_cents: i64,
    pub ytd_property_tax_cents: i64,
    pub ytd_taxable_interest_cents: i64,
    pub ytd_qualified_dividends_cents: i64,
    pub ytd_realized_cap_gains_cents: i64,
    pub ytd_529_contributions_cents: HashMap<String, i64>,
    pub ytd_529_non_qualified_earnings_cents: i64,
}

impl AccountManager {
    pub fn new(accounts: &IndexMap<String, AccountModel>, base_seed: u64) -> Self {
        let mut mgr = Self {
            configs: accounts.clone(),
            balances: HashMap::new(),
            initial_principals: HashMap::new(),
            cost_bases: HashMap::new(),
            growth_remainders: HashMap::new(),
            monthly_unposted_interest: HashMap::new(),
            account_rngs: HashMap::new(),
            overdraft_fee_count_today: HashMap::new(),
            roth_conversion_seasoning: Vec::new(),
            in_grace_period: HashMap::new(),
            unposted_card_interest: HashMap::new(),
            unredeemed_rewards: HashMap::new(),
            reward_remainders: HashMap::new(),
            statement_balance_cents: HashMap::new(),
            remaining_statement_due_cents: HashMap::new(),
            payments_since_statement_cents: HashMap::new(),
            minimum_due_cents: HashMap::new(),
            unposted_loan_interest: HashMap::new(),
            scheduled_pi_cents: HashMap::new(),
            asset_values_cents: HashMap::new(),
            declined_tx_count: 0,
            total_overdraft_fees_cents: 0,
            total_late_fees_cents: 0,
            total_interest_paid_cents: 0,
            ytd_mortgage_interest_cents: 0,
            ytd_property_tax_cents: 0,
            ytd_taxable_interest_cents: 0,
            ytd_qualified_dividends_cents: 0,
            ytd_realized_cap_gains_cents: 0,
            ytd_529_contributions_cents: HashMap::new(),
            ytd_529_non_qualified_earnings_cents: 0,
        };
        for (name, cfg) in accounts {
            mgr.init_single_account(name, cfg, base_seed);
        }
        mgr
    }

    pub fn init_single_account(&mut self, name: &str, cfg: &AccountModel, base_seed: u64) {
        self.configs.insert(name.to_string(), cfg.clone());
        self.account_rngs.insert(name.to_string(), SimRng::derive(base_seed, "account", name));
        self.growth_remainders.insert(name.to_string(), 0.0);
        self.monthly_unposted_interest.insert(name.to_string(), 0.0);
        self.overdraft_fee_count_today.insert(name.to_string(), 0);
        self.unposted_card_interest.insert(name.to_string(), 0.0);
        self.unredeemed_rewards.insert(name.to_string(), 0);
        self.reward_remainders.insert(name.to_string(), 0.0);
        self.statement_balance_cents.insert(name.to_string(), 0);
        self.remaining_statement_due_cents.insert(name.to_string(), 0);
        self.payments_since_statement_cents.insert(name.to_string(), 0);
        self.minimum_due_cents.insert(name.to_string(), 0);
        self.unposted_loan_interest.insert(name.to_string(), 0.0);

        let is_liab = is_liability_kind(&cfg.kind);
        let bal_cents = if let Some(p) = cfg.principal {
            let p_cents = py_round(p * 100.0).abs();
            self.initial_principals.insert(name.to_string(), p_cents);
            -p_cents
        } else if is_liab {
            let p_cents = py_round(cfg.balance * 100.0).abs();
            self.initial_principals.insert(name.to_string(), p_cents);
            -p_cents
        } else {
            py_round(cfg.balance * 100.0)
        };
        self.balances.insert(name.to_string(), bal_cents);

        if matches!(cfg.kind.as_str(), "investment" | "college_529") {
            let basis = cfg.initial_cost_basis.map(|b| py_round(b * 100.0)).unwrap_or_else(|| bal_cents.max(0));
            self.cost_bases.insert(name.to_string(), basis);
        }
        if cfg.kind == "credit_card" {
            self.in_grace_period.insert(name.to_string(), bal_cents == 0);
            if bal_cents < 0 {
                let stmt = -bal_cents;
                self.statement_balance_cents.insert(name.to_string(), stmt);
                self.remaining_statement_due_cents.insert(name.to_string(), stmt);
            }
        }
        if is_loan_kind(&cfg.kind) {
            let init_p = *self.initial_principals.get(name).unwrap_or(&0);
            self.scheduled_pi_cents.insert(name.to_string(), Self::calc_scheduled_pi(cfg, init_p));
            self.asset_values_cents.insert(name.to_string(), py_round(cfg.asset_value * 100.0));
        }
    }

    pub fn calc_scheduled_pi(cfg: &AccountModel, principal_cents: i64) -> i64 {
        if let Some(mp) = cfg.monthly_payment {
            return py_round(mp * 100.0);
        }
        let n_periods = cfg.term_months.unwrap_or(360).max(1);
        let monthly_rate = cfg.apr / 12.0;
        if monthly_rate == 0.0 {
            return (principal_cents as f64 / n_periods as f64).ceil() as i64;
        }
        let factor = (1.0 + monthly_rate).powi(n_periods);
        let num = principal_cents as f64 * monthly_rate * factor;
        let denom = factor - 1.0;
        py_round(num / denom)
    }

    fn get_active_rate(&self, name: &str, d: NaiveDate) -> f64 {
        let cfg = &self.configs[name];
        for step in &cfg.rate_steps {
            if step.start <= d && step.end.map_or(true, |ed| d <= ed) {
                return step.rate;
            }
        }
        if let Some(er) = cfg.expected_return {
            return er;
        }
        if let Some(apy) = cfg.apy {
            return apy;
        }
        cfg.annual_growth_rate
    }

    fn get_active_volatility(&self, name: &str, d: NaiveDate) -> f64 {
        let cfg = &self.configs[name];
        for step in &cfg.rate_steps {
            if step.start <= d && step.end.map_or(true, |ed| d <= ed) {
                if let Some(vol) = step.volatility {
                    return vol;
                }
            }
        }
        cfg.volatility
    }

    pub fn record_deposit(&mut self, account_name: &str, amount_cents: i64) {
        let next_bal = self.balances.get(account_name).copied().unwrap_or(0) + amount_cents;
        self.balances.insert(account_name.to_string(), next_bal);
        if let Some(cfg) = self.configs.get(account_name) {
            if cfg.kind == "college_529" {
                let prev = self.ytd_529_contributions_cents.get(account_name).copied().unwrap_or(0);
                self.ytd_529_contributions_cents.insert(account_name.to_string(), prev + amount_cents);
            }
            if matches!(cfg.kind.as_str(), "investment" | "college_529") {
                let prev_b = self.cost_bases.get(account_name).copied().unwrap_or(0);
                self.cost_bases.insert(account_name.to_string(), prev_b + amount_cents);
            }
            if cfg.kind == "credit_card" {
                let due = self.remaining_statement_due_cents.get(account_name).copied().unwrap_or(0);
                self.remaining_statement_due_cents.insert(account_name.to_string(), (due - amount_cents).max(0));
                let paid = self.payments_since_statement_cents.get(account_name).copied().unwrap_or(0);
                self.payments_since_statement_cents.insert(account_name.to_string(), paid + amount_cents);
            }
        }
    }

    pub fn record_withdrawal(&mut self, account_name: &str, amount_cents: i64, category: &str, tags: &[String]) {
        if let Some(cfg) = self.configs.get(account_name) {
            if matches!(cfg.kind.as_str(), "investment" | "college_529") {
                let pre_bal = self.balances.get(account_name).copied().unwrap_or(0);
                if pre_bal > 0 {
                    let frac_sold = (amount_cents as f64 / pre_bal as f64).min(1.0);
                    let existing_basis = self.cost_bases.get(account_name).copied().unwrap_or(0);
                    let basis_removed = py_round(existing_basis as f64 * frac_sold);
                    let realized_gain = amount_cents - basis_removed;
                    self.cost_bases.insert(account_name.to_string(), (existing_basis - basis_removed).max(0));
                    if cfg.kind == "college_529" {
                        let is_qual = category == "education" || tags.iter().any(|t| t == "529_qualified");
                        if !is_qual && realized_gain > 0 {
                            self.ytd_529_non_qualified_earnings_cents += realized_gain;
                        }
                    } else {
                        self.ytd_realized_cap_gains_cents += realized_gain;
                    }
                }
            }
        }
        let next_bal = self.balances.get(account_name).copied().unwrap_or(0) - amount_cents;
        self.balances.insert(account_name.to_string(), next_bal);
    }

    pub fn charge_credit_card(&mut self, card_name: &str, amount_cents: i64, category: Option<&str>) -> bool {
        let cfg = &self.configs[card_name];
        let cur_bal = self.balances.get(card_name).copied().unwrap_or(0);
        if let Some(limit) = cfg.credit_limit {
            let limit_cents = py_round(limit * 100.0);
            let projected_owed = -(cur_bal - amount_cents);
            if projected_owed > limit_cents {
                self.declined_tx_count += 1;
                return false;
            }
        }
        self.balances.insert(card_name.to_string(), cur_bal - amount_cents);
        let rate = category
            .and_then(|c| cfg.category_cashback.get(c).copied())
            .unwrap_or(cfg.cashback_pct);
        let prev_rem = self.reward_remainders.get(card_name).copied().unwrap_or(0.0);
        let exact_reward = amount_cents as f64 * rate + prev_rem;
        let reward_cents = py_round(exact_reward);
        self.reward_remainders.insert(card_name.to_string(), exact_reward - reward_cents as f64);
        let prev_rew = self.unredeemed_rewards.get(card_name).copied().unwrap_or(0);
        self.unredeemed_rewards.insert(card_name.to_string(), prev_rew + reward_cents);
        true
    }

    pub fn accrue_daily_liabilities(&mut self, current_date: NaiveDate) {
        let keys: Vec<String> = self.configs.keys().cloned().collect();
        for name in keys {
            let cfg = &self.configs[&name];
            let bal = self.balances.get(&name).copied().unwrap_or(0);
            if cfg.kind == "credit_card" {
                let promo_active = cfg.promo_end.map_or(false, |pe| current_date <= pe);
                let active_apr = if promo_active { cfg.promo_apr.unwrap_or(cfg.apr) } else { cfg.apr };
                let grace = self.in_grace_period.get(&name).copied().unwrap_or(false);
                if !grace && bal < 0 && active_apr > 0.0 {
                    let owed = (-bal) as f64;
                    let entry = self.unposted_card_interest.entry(name).or_insert(0.0);
                    *entry += owed * (active_apr / 365.0);
                }
            } else if is_loan_kind(&cfg.kind) && bal < 0 && cfg.apr > 0.0 {
                let owed = (-bal) as f64;
                let entry = self.unposted_loan_interest.entry(name).or_insert(0.0);
                *entry += owed * (cfg.apr / 365.0);
            }
        }
    }

    pub fn process_credit_card_due_date(&mut self, card_name: &str, current_date: NaiveDate, ledger: &mut Ledger) {
        let cfg = self.configs[card_name].clone();
        let due_resolved = resolve_day_of_month(current_date.year(), current_date.month(), &IntOrStr::Int(cfg.due_day));
        if current_date.day() != due_resolved {
            return;
        }
        if let Some(autopay) = &cfg.autopay {
            if autopay.enabled {
                let cur_bal = self.balances.get(card_name).copied().unwrap_or(0);
                let target_cents = match autopay.mode.as_str() {
                    "statement_balance" => self.remaining_statement_due_cents.get(card_name).copied().unwrap_or(0),
                    "minimum_due" => {
                        let min_d = self.minimum_due_cents.get(card_name).copied().unwrap_or(0);
                        let paid = self.payments_since_statement_cents.get(card_name).copied().unwrap_or(0);
                        (min_d - paid).max(0)
                    }
                    "full_balance" => (-cur_bal).max(0),
                    _ => {
                        let fixed = py_round(autopay.fixed_amount * 100.0);
                        (-cur_bal).max(0).min(fixed)
                    }
                };
                if target_cents > 0 {
                    let from_acc = autopay.from_account.clone();
                    self.record_withdrawal(&from_acc, target_cents, "", &[]);
                    self.record_deposit(card_name, target_cents);
                    ledger.append(current_date, &format!("{card_name} Autopay"), -target_cents, &from_acc, self.balances[&from_acc]);
                    ledger.append(current_date, &format!("{card_name} Autopay"), target_cents, card_name, self.balances[card_name]);
                }
            }
        }

        let rem_due = self.remaining_statement_due_cents.get(card_name).copied().unwrap_or(0);
        self.in_grace_period.insert(card_name.to_string(), rem_due == 0);

        let min_due = self.minimum_due_cents.get(card_name).copied().unwrap_or(0);
        let payments = self.payments_since_statement_cents.get(card_name).copied().unwrap_or(0);
        if min_due > 0 && payments < min_due {
            let late_fee_cents = py_round(cfg.late_fee * 100.0);
            let next_bal = self.balances[card_name] - late_fee_cents;
            self.balances.insert(card_name.to_string(), next_bal);
            self.total_late_fees_cents += late_fee_cents;
            ledger.append(current_date, &format!("{card_name} Late Fee"), -late_fee_cents, card_name, next_bal);
        }
    }

    pub fn process_credit_card_statement(&mut self, card_name: &str, current_date: NaiveDate, ledger: &mut Ledger) {
        let cfg = self.configs[card_name].clone();
        let stmt_day = resolve_day_of_month(current_date.year(), current_date.month(), &IntOrStr::Int(cfg.statement_day));
        if current_date.day() != stmt_day {
            return;
        }
        let unposted = self.unposted_card_interest.get(card_name).copied().unwrap_or(0.0);
        let accrued_interest = py_round(unposted);
        self.unposted_card_interest.insert(card_name.to_string(), unposted - accrued_interest as f64);
        if accrued_interest > 0 {
            let next_bal = self.balances[card_name] - accrued_interest;
            self.balances.insert(card_name.to_string(), next_bal);
            self.total_interest_paid_cents += accrued_interest;
            ledger.append(current_date, &format!("{card_name} Interest Charge"), -accrued_interest, card_name, next_bal);
        }

        let reward_cents = self.unredeemed_rewards.get(card_name).copied().unwrap_or(0);
        if reward_cents > 0 {
            if let Some(target_acc) = &cfg.rewards_to_account {
                let next_t = self.balances.get(target_acc).copied().unwrap_or(0) + reward_cents;
                self.balances.insert(target_acc.clone(), next_t);
                ledger.append(current_date, &format!("{card_name} Cashback Reward"), reward_cents, target_acc, next_t);
            } else {
                let next_bal = self.balances[card_name] + reward_cents;
                self.balances.insert(card_name.to_string(), next_bal);
                ledger.append(current_date, &format!("{card_name} Cashback Statement Credit"), reward_cents, card_name, next_bal);
            }
            self.unredeemed_rewards.insert(card_name.to_string(), 0);
        }

        let stmt_balance = (-self.balances[card_name]).max(0);
        self.statement_balance_cents.insert(card_name.to_string(), stmt_balance);
        self.remaining_statement_due_cents.insert(card_name.to_string(), stmt_balance);
        self.payments_since_statement_cents.insert(card_name.to_string(), 0);
        if stmt_balance == 0 {
            self.minimum_due_cents.insert(card_name.to_string(), 0);
        } else {
            let pct_min = py_round(stmt_balance as f64 * cfg.min_payment_pct) + accrued_interest;
            let floor_cents = py_round(cfg.min_payment_floor * 100.0);
            self.minimum_due_cents.insert(card_name.to_string(), stmt_balance.min(floor_cents.max(pct_min)));
        }
    }

    pub fn process_loan_payment(&mut self, loan_name: &str, current_date: NaiveDate, ledger: &mut Ledger) {
        let cfg = self.configs[loan_name].clone();
        let pay_day = resolve_day_of_month(current_date.year(), current_date.month(), &IntOrStr::Int(cfg.payment_day));
        if current_date.day() != pay_day {
            return;
        }
        if cfg.payment_start.map_or(false, |s| current_date < s) {
            return;
        }
        if cfg.payment_end.map_or(false, |e| current_date > e) {
            return;
        }
        if self.balances.get(loan_name).copied().unwrap_or(0) >= 0 {
            return;
        }

        let unposted = self.unposted_loan_interest.get(loan_name).copied().unwrap_or(0.0);
        let interest_cents = py_round(unposted);
        self.unposted_loan_interest.insert(loan_name.to_string(), unposted - interest_cents as f64);
        if interest_cents > 0 {
            let next_bal = self.balances[loan_name] - interest_cents;
            self.balances.insert(loan_name.to_string(), next_bal);
            self.total_interest_paid_cents += interest_cents;
            if cfg.kind == "mortgage" {
                self.ytd_mortgage_interest_cents += interest_cents;
            }
            ledger.append(current_date, &format!("{loan_name} Interest"), -interest_cents, loan_name, next_bal);
        }

        let funding_acc = cfg.payment_from_account.as_deref().unwrap_or("checking");
        let scheduled_pi = self.scheduled_pi_cents.get(loan_name).copied().unwrap_or(0);
        let extra = py_round(cfg.extra_monthly_principal * 100.0);
        let total_pi = scheduled_pi + extra;
        let loan_bal = self.balances[loan_name];
        let pi_transfer = (-loan_bal).min(total_pi);

        if pi_transfer > 0 {
            let f_bal = self.balances.get(funding_acc).copied().unwrap_or(0) - pi_transfer;
            let l_bal = self.balances[loan_name] + pi_transfer;
            self.balances.insert(funding_acc.to_string(), f_bal);
            self.balances.insert(loan_name.to_string(), l_bal);
            ledger.append(current_date, &format!("{loan_name} Payment"), -pi_transfer, funding_acc, f_bal);
            ledger.append(current_date, &format!("{loan_name} Payment"), pi_transfer, loan_name, l_bal);
        }

        if cfg.kind == "mortgage" {
            let cur_asset = self.asset_values_cents.get(loan_name).copied().unwrap_or_else(|| py_round(cfg.asset_value * 100.0));
            let tax_portion = cur_asset as f64 * cfg.property_tax_annual_pct;
            let ins_portion = cfg.home_insurance_annual * 100.0;
            let escrow_cents = py_round((tax_portion + ins_portion) / 12.0);
            let prop_tax_cents = py_round(tax_portion / 12.0);
            if escrow_cents > 0 {
                let f_bal = self.balances.get(funding_acc).copied().unwrap_or(0) - escrow_cents;
                self.balances.insert(funding_acc.to_string(), f_bal);
                self.ytd_property_tax_cents += prop_tax_cents;
                ledger.append(current_date, &format!("{loan_name} Escrow Tax and Insurance"), -escrow_cents, funding_acc, f_bal);
            }
            let cur_ltv = (-self.balances[loan_name]) as f64 / cur_asset.max(1) as f64;
            if cfg.pmi_annual_pct > 0.0 && cur_ltv > cfg.pmi_drop_ltv {
                let init_p = self.initial_principals.get(loan_name).copied().unwrap_or(cur_asset);
                let pmi_cents = py_round(init_p as f64 * cfg.pmi_annual_pct / 12.0);
                if pmi_cents > 0 {
                    let f_bal = self.balances.get(funding_acc).copied().unwrap_or(0) - pmi_cents;
                    self.balances.insert(funding_acc.to_string(), f_bal);
                    ledger.append(current_date, &format!("{loan_name} PMI"), -pmi_cents, funding_acc, f_bal);
                }
            }
        }
    }

    pub fn process_investment_returns_and_savings(&mut self, current_date: NaiveDate, ledger: &mut Ledger) {
        let last_day = days_in_month(current_date.year(), current_date.month());
        let is_month_end = current_date.day() == last_day;
        let keys: Vec<String> = self.configs.keys().cloned().collect();

        for name in keys {
            let cfg = self.configs[&name].clone();
            if is_liability_kind(&cfg.kind) {
                continue;
            }
            let active_rate = self.get_active_rate(&name, current_date);
            let active_vol = self.get_active_volatility(&name, current_date);

            if matches!(cfg.kind.as_str(), "savings" | "hysa" | "cd" | "checking") && active_vol == 0.0 {
                let bal = self.balances[&name];
                if bal > 0 && active_rate != 0.0 {
                    let daily_rate = (1.0 + active_rate).powf(1.0 / 365.0) - 1.0;
                    if cfg.interest_posting == "daily" {
                        let exact = bal as f64 * daily_rate + self.growth_remainders[&name];
                        let growth = py_round(exact);
                        self.growth_remainders.insert(name.clone(), exact - growth as f64);
                        if growth > 0 {
                            let next_bal = self.balances[&name] + growth;
                            self.balances.insert(name.clone(), next_bal);
                            ledger.append(current_date, &format!("{name} Investment Growth"), growth, &name, next_bal);
                        }
                    } else {
                        let prev_unposted = self.monthly_unposted_interest[&name];
                        let eff_bal = bal as f64 + prev_unposted;
                        let next_unposted = prev_unposted + eff_bal * daily_rate;
                        self.monthly_unposted_interest.insert(name.clone(), next_unposted);
                        if is_month_end {
                            let posted = py_round(next_unposted);
                            self.monthly_unposted_interest.insert(name.clone(), next_unposted - posted as f64);
                            if posted > 0 {
                                let next_bal = self.balances[&name] + posted;
                                self.balances.insert(name.clone(), next_bal);
                                self.ytd_taxable_interest_cents += posted;
                                ledger.append(current_date, &format!("{name} Monthly Interest"), posted, &name, next_bal);
                            }
                        }
                    }
                }
            } else if is_investment_kind(&cfg.kind) {
                let div_deduction = if cfg.return_includes_dividends { cfg.dividend_yield } else { 0.0 };
                let net_annual = active_rate - cfg.expense_ratio - div_deduction;
                let bal = self.balances[&name];
                if bal > 0 {
                    let daily_rate = if active_vol == 0.0 {
                        (1.0 + net_annual).powf(1.0 / 365.0) - 1.0
                    } else {
                        let log_exp = (1.0 + net_annual).max(1e-6).ln();
                        let variance_drag = 0.5 * active_vol * active_vol;
                        let daily_drift = (log_exp - variance_drag) / 365.0;
                        let daily_sigma = active_vol / 365.0_f64.sqrt();
                        let rng = self.account_rngs.get_mut(&name).expect("account rng");
                        let log_ret = rng.normal(daily_drift, daily_sigma);
                        log_ret.exp() - 1.0
                    };
                    let exact = bal as f64 * daily_rate + self.growth_remainders[&name];
                    let growth = py_round(exact);
                    self.growth_remainders.insert(name.clone(), exact - growth as f64);
                    if growth != 0 {
                        let next_bal = self.balances[&name] + growth;
                        self.balances.insert(name.clone(), next_bal);
                        ledger.append(current_date, &format!("{name} Investment Growth"), growth, &name, next_bal);
                    }
                }

                if cfg.dividend_yield > 0.0 && self.balances[&name] > 0 {
                    let mut period_yield = 0.0;
                    let mut should_fire = false;
                    if cfg.dividend_schedule == "monthly" && is_month_end {
                        period_yield = cfg.dividend_yield / 12.0;
                        should_fire = true;
                    } else if cfg.dividend_schedule == "quarterly"
                        && is_month_end
                        && matches!(current_date.month(), 3 | 6 | 9 | 12)
                    {
                        period_yield = cfg.dividend_yield / 4.0;
                        should_fire = true;
                    }
                    if should_fire {
                        let div_cents = py_round(self.balances[&name] as f64 * period_yield);
                        if div_cents > 0 {
                            if cfg.drip {
                                self.record_deposit(&name, div_cents);
                                ledger.append(current_date, &format!("{name} Dividend Reinvestment"), div_cents, &name, self.balances[&name]);
                            } else {
                                let target_acc = cfg.dividend_to_account.as_deref().unwrap_or("checking");
                                let next_t = self.balances.get(target_acc).copied().unwrap_or(0) + div_cents;
                                self.balances.insert(target_acc.to_string(), next_t);
                                if cfg.kind == "investment" {
                                    self.ytd_qualified_dividends_cents += div_cents;
                                }
                                ledger.append(current_date, &format!("{name} Cash Dividend"), div_cents, target_acc, next_t);
                            }
                        }
                    }
                }
            }

            if cfg.asset_appreciation_rate != 0.0 {
                let cur_val = self.asset_values_cents.get(&name).copied().unwrap_or(0);
                let daily_appr = (1.0 + cfg.asset_appreciation_rate).powf(1.0 / 365.25) - 1.0;
                let new_val = py_round(cur_val as f64 * (1.0 + daily_appr));
                self.asset_values_cents.insert(name.clone(), new_val);
            }

            if cfg.kind == "checking" && is_month_end && cfg.monthly_maintenance_fee > 0.0 {
                let waiver = py_round(cfg.min_balance_for_fee_waiver * 100.0);
                if self.balances[&name] < waiver {
                    let fee = py_round(cfg.monthly_maintenance_fee * 100.0);
                    let next_bal = self.balances[&name] - fee;
                    self.balances.insert(name.clone(), next_bal);
                    ledger.append(current_date, &format!("{name} Maintenance Fee"), -fee, &name, next_bal);
                }
            }
        }
    }
}
