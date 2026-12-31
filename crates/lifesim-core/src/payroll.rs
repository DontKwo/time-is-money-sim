use chrono::{Datelike, NaiveDate};
use std::collections::HashMap;

use crate::amounts::{get_amount_cents, sample_base_dollars};
use crate::ledger::Ledger;
use crate::macro_model::MacroState;
use crate::py_round;
use crate::rng::SimRng;
use crate::tax_tables::{default_tax_year, get_table, FilingStatus};
use crate::taxes::{compute_fica_cents, compute_progressive_tax_cents, scale_brackets};
use crate::types::{BonusSpec, MatchTier, PaycheckModel, RSUGrantModel, TaxBracket, TaxConfigModel};

/// Track annual payroll withholding, deferrals, employer match, and ESPP escrow.
#[derive(Debug, Clone)]
pub struct PayrollState {
    pub year: i32,
    pub ytd_gross_cents: i64,
    pub ytd_gross_by_job_cents: HashMap<String, i64>,
    pub ytd_fica_wages_cents: i64,
    pub ytd_taxable_ordinary_cents: i64,
    pub ytd_emp_401k_cents: i64,
    pub ytd_emp_401k_by_job_cents: HashMap<String, i64>,
    pub ytd_total_401k_by_job_cents: HashMap<String, i64>,
    pub ytd_employer_match_by_job_cents: HashMap<String, i64>,
    pub ytd_hsa_cents: i64,
    pub ytd_fsa_cents: i64,
    pub ytd_espp_by_job_cents: HashMap<String, i64>,
    pub ytd_fed_withheld_cents: i64,
    pub ytd_state_withheld_cents: i64,
    pub ytd_fica_withheld_cents: i64,
    pub unclaimed_401k_match_cents: i64,
    pub paycheck_counts_this_year: HashMap<String, i32>,
    pub unvested_match_by_job_cents: HashMap<String, i64>,
}

impl PayrollState {
    pub fn new(year: i32) -> Self {
        Self {
            year,
            ytd_gross_cents: 0,
            ytd_gross_by_job_cents: HashMap::new(),
            ytd_fica_wages_cents: 0,
            ytd_taxable_ordinary_cents: 0,
            ytd_emp_401k_cents: 0,
            ytd_emp_401k_by_job_cents: HashMap::new(),
            ytd_total_401k_by_job_cents: HashMap::new(),
            ytd_employer_match_by_job_cents: HashMap::new(),
            ytd_hsa_cents: 0,
            ytd_fsa_cents: 0,
            ytd_espp_by_job_cents: HashMap::new(),
            ytd_fed_withheld_cents: 0,
            ytd_state_withheld_cents: 0,
            ytd_fica_withheld_cents: 0,
            unclaimed_401k_match_cents: 0,
            paycheck_counts_this_year: HashMap::new(),
            unvested_match_by_job_cents: HashMap::new(),
        }
    }

    pub fn reset_year(&mut self, new_year: i32) {
        self.year = new_year;
        self.ytd_gross_cents = 0;
        self.ytd_gross_by_job_cents.clear();
        self.ytd_fica_wages_cents = 0;
        self.ytd_taxable_ordinary_cents = 0;
        self.ytd_emp_401k_cents = 0;
        self.ytd_emp_401k_by_job_cents.clear();
        self.ytd_total_401k_by_job_cents.clear();
        self.ytd_employer_match_by_job_cents.clear();
        self.ytd_hsa_cents = 0;
        self.ytd_fsa_cents = 0;
        self.ytd_espp_by_job_cents.clear();
        self.ytd_fed_withheld_cents = 0;
        self.ytd_state_withheld_cents = 0;
        self.ytd_fica_withheld_cents = 0;
        self.paycheck_counts_this_year.clear();
    }
}

pub fn infer_pay_periods(paycheck: &PaycheckModel) -> i32 {
    if let Some(pp) = paycheck.pay_periods_per_year {
        return pp;
    }
    let sched = &paycheck.schedule;
    if sched.weekly.is_some() {
        return 52;
    }
    if sched.biweekly.is_some() {
        return 26;
    }
    if sched.semimonthly.is_some() {
        return 24;
    }
    if sched.monthly.is_some() {
        return 12;
    }
    26
}

pub fn resolve_annual_salary(paycheck: &PaycheckModel, current_date: NaiveDate, sim_start: NaiveDate) -> f64 {
    let mut base_salary = paycheck.annual_salary.unwrap_or(0.0);
    let mut effective_anchor = paycheck.schedule.start.unwrap_or(sim_start);

    if !paycheck.salary_steps.is_empty() {
        if let Some(latest) = paycheck
            .salary_steps
            .iter()
            .filter(|s| s.start <= current_date)
            .max_by_key(|s| s.start)
        {
            base_salary = latest.annual_salary;
            effective_anchor = latest.start;
        }
    }

    let mut raise_count = 0;
    if paycheck.annual_raise_pct > 0.0 {
        for year_val in effective_anchor.year()..=current_date.year() {
            if let Some(raise_date) = NaiveDate::from_ymd_opt(year_val, paycheck.raise_month as u32, paycheck.raise_day as u32) {
                if raise_date > effective_anchor && raise_date <= current_date {
                    raise_count += 1;
                }
            }
        }
    }
    let mult = (1.0 + paycheck.annual_raise_pct).powi(raise_count);
    base_salary * mult
}

fn calc_gross_pay_cents(paycheck: &PaycheckModel, current_date: NaiveDate, sim_start: NaiveDate, rng: &mut SimRng) -> i64 {
    if let Some(gpp) = &paycheck.gross_per_period {
        return get_amount_cents(gpp, rng);
    }
    if let Some(hp) = &paycheck.hourly_pay {
        let hours = match &hp.hours_per_period {
            crate::types::HoursPerPeriod::Fixed(v) => *v,
            crate::types::HoursPerPeriod::Normal(vals) => {
                if vals.len() == 2 {
                    rng.normal(vals[0], vals[1]).max(0.0)
                } else {
                    0.0
                }
            }
        };
        let regular_hours = hours.min(hp.overtime_threshold);
        let ot_hours = (hours - hp.overtime_threshold).max(0.0);
        let reg_dollars = regular_hours * hp.hourly_rate;
        let ot_dollars = ot_hours * hp.hourly_rate * hp.overtime_multiplier;
        return py_round((reg_dollars + ot_dollars) * 100.0);
    }
    let active_salary = resolve_annual_salary(paycheck, current_date, sim_start);
    let periods = infer_pay_periods(paycheck).max(1);
    py_round((active_salary / periods as f64) * 100.0)
}

pub fn process_paycheck(
    paycheck: &PaycheckModel,
    current_date: NaiveDate,
    sim_start: NaiveDate,
    payroll_state: &mut PayrollState,
    balances: &mut HashMap<String, i64>,
    ledger: &mut Ledger,
    tax_config: Option<&TaxConfigModel>,
    macro_state: Option<&MacroState>,
    rng: &mut SimRng,
) {
    let job_name = paycheck.name.clone();
    let count = *payroll_state.paycheck_counts_this_year.get(&job_name).unwrap_or(&0) + 1;
    payroll_state.paycheck_counts_this_year.insert(job_name.clone(), count);
    let is_first = count == 1;

    let gross_cents = calc_gross_pay_cents(paycheck, current_date, sim_start, rng);
    payroll_state.ytd_gross_cents += gross_cents;
    *payroll_state.ytd_gross_by_job_cents.entry(job_name.clone()).or_insert(0) += gross_cents;

    let pretax_med_cents = gross_cents.min(py_round(paycheck.pretax_deductions_per_period * 100.0));
    let mut emp_fsa_cents = 0;
    if let Some(fsa) = &paycheck.fsa {
        if fsa.enabled {
            let fsa_limit = py_round(fsa.annual_contribution * 100.0);
            let fsa_room = (fsa_limit - payroll_state.ytd_fsa_cents).max(0);
            let periods = infer_pay_periods(paycheck).max(1);
            let desired_fsa = py_round(fsa_limit as f64 / periods as f64);
            let allowed = fsa_room.min((gross_cents - pretax_med_cents).max(0));
            emp_fsa_cents = desired_fsa.min(allowed);
            payroll_state.ytd_fsa_cents += emp_fsa_cents;
            if emp_fsa_cents > 0 {
                let next_b = balances.get(&fsa.to_account).copied().unwrap_or(0) + emp_fsa_cents;
                balances.insert(fsa.to_account.clone(), next_b);
                ledger.append(current_date, &format!("{job_name} FSA Contribution"), emp_fsa_cents, &fsa.to_account, next_b);
            }
        }
    }

    let mut emp_hsa_cents = 0;
    if let Some(hsa) = &paycheck.hsa {
        if hsa.enabled {
            let mut annual_cap = hsa.annual_limit.unwrap_or_else(|| get_table(default_tax_year()).hsa_limit_self as f64);
            if let Some(ms) = macro_state {
                annual_cap = ms.get_indexed_limit(annual_cap, 50.0);
            }
            let hsa_limit_cents = py_round(annual_cap * 100.0);
            let mut hsa_room = (hsa_limit_cents - payroll_state.ytd_hsa_cents).max(0);
            let seed_cents = if is_first { py_round(hsa.employer_annual_seed * 100.0) } else { 0 };
            let desired_er = py_round(hsa.employer_per_period * 100.0) + seed_cents;
            let er_hsa_cents = hsa_room.min(desired_er);
            hsa_room = (hsa_room - er_hsa_cents).max(0);

            let fixed_emp = py_round(hsa.employee_per_period * 100.0);
            let pct_emp = py_round(gross_cents as f64 * hsa.employee_pct);
            let allowed_emp = hsa_room.min((gross_cents - pretax_med_cents - emp_fsa_cents).max(0));
            emp_hsa_cents = (fixed_emp + pct_emp).min(allowed_emp);
            payroll_state.ytd_hsa_cents += er_hsa_cents + emp_hsa_cents;

            if er_hsa_cents > 0 {
                let next_b = balances.get(&hsa.to_account).copied().unwrap_or(0) + er_hsa_cents;
                balances.insert(hsa.to_account.clone(), next_b);
                ledger.append(current_date, &format!("{job_name} HSA Employer"), er_hsa_cents, &hsa.to_account, next_b);
            }
            if emp_hsa_cents > 0 {
                let next_b = balances.get(&hsa.to_account).copied().unwrap_or(0) + emp_hsa_cents;
                balances.insert(hsa.to_account.clone(), next_b);
                ledger.append(current_date, &format!("{job_name} HSA Employee"), emp_hsa_cents, &hsa.to_account, next_b);
            }
        }
    }

    let mut trad_401k_cents = 0;
    let mut roth_401k_cents = 0;
    let active_tax_year = tax_config.and_then(|t| t.tax_year).unwrap_or_else(default_tax_year);
    let mut total_415c_cap_cents = get_table(active_tax_year).limit_401k_total * 100;

    if let Some(ret) = &paycheck.retirement_401k {
        if ret.enabled {
            let anchor_year = paycheck.schedule.start.unwrap_or(sim_start).year();
            let years_elapsed = (current_date.year() - anchor_year).max(0);
            let escalated_trad = ret.traditional_pct + years_elapsed as f64 * ret.auto_escalate_pct_per_year;
            let trad_pct = escalated_trad.min(ret.auto_escalate_max_pct);
            let desired_trad = py_round(gross_cents as f64 * trad_pct) + py_round(ret.traditional_fixed * 100.0);
            let desired_roth = py_round(gross_cents as f64 * ret.roth_pct) + py_round(ret.roth_fixed * 100.0);

            let table = get_table(active_tax_year);
            let mut emp_limit = ret.annual_employee_limit.unwrap_or(table.limit_401k_elective as f64) + ret.catch_up_limit;
            let mut total_limit = ret.annual_total_limit.unwrap_or(table.limit_401k_total as f64);
            if let Some(ms) = macro_state {
                emp_limit = ms.get_indexed_limit(emp_limit, 500.0);
                total_limit = ms.get_indexed_limit(total_limit, 500.0);
            }
            total_415c_cap_cents = py_round(total_limit * 100.0);
            let emp_cap_cents = py_round(emp_limit * 100.0);
            let emp_room = (emp_cap_cents - payroll_state.ytd_emp_401k_cents).max(0);
            let job_total = payroll_state.ytd_total_401k_by_job_cents.get(&job_name).copied().unwrap_or(0);
            let room_415c = (total_415c_cap_cents - job_total).max(0);
            let avail_sal = (gross_cents - pretax_med_cents - emp_hsa_cents - emp_fsa_cents).max(0);
            let eff_room = emp_room.min(room_415c).min(avail_sal);

            trad_401k_cents = desired_trad.min(eff_room);
            roth_401k_cents = desired_roth.min(eff_room - trad_401k_cents);
            let added = trad_401k_cents + roth_401k_cents;
            payroll_state.ytd_emp_401k_cents += added;
            *payroll_state.ytd_emp_401k_by_job_cents.entry(job_name.clone()).or_insert(0) += added;
            payroll_state.ytd_total_401k_by_job_cents.insert(job_name.clone(), job_total + added);

            if trad_401k_cents > 0 {
                if let Some(trad_acc) = &ret.traditional_account {
                    let next_b = balances.get(trad_acc).copied().unwrap_or(0) + trad_401k_cents;
                    balances.insert(trad_acc.clone(), next_b);
                    ledger.append(current_date, &format!("{job_name} 401k Traditional"), trad_401k_cents, trad_acc, next_b);
                }
            }
            if roth_401k_cents > 0 {
                if let Some(roth_acc) = &ret.roth_account {
                    let next_b = balances.get(roth_acc).copied().unwrap_or(0) + roth_401k_cents;
                    balances.insert(roth_acc.clone(), next_b);
                    ledger.append(current_date, &format!("{job_name} 401k Roth"), roth_401k_cents, roth_acc, next_b);
                }
            }

            if let Some(match_spec) = &ret.employer_match {
                if match_spec.enabled {
                    let tiers: Vec<MatchTier> = if !match_spec.tiers.is_empty() {
                        match_spec.tiers.clone()
                    } else {
                        vec![MatchTier { match_rate: match_spec.match_rate, band_pct: match_spec.up_to_pct }]
                    };
                    let emp_def = trad_401k_cents + roth_401k_cents;
                    let actual_emp_pct = if gross_cents > 0 { emp_def as f64 / gross_cents as f64 } else { 0.0 };
                    let mut rem_pct = actual_emp_pct;
                    let mut matched_pct = 0.0;
                    let mut max_possible_pct = 0.0;
                    for t in &tiers {
                        max_possible_pct += t.band_pct * t.match_rate;
                        let used = rem_pct.min(t.band_pct);
                        matched_pct += used * t.match_rate;
                        rem_pct = (rem_pct - used).max(0.0);
                    }
                    let raw_match = py_round(gross_cents as f64 * matched_pct);
                    let max_match = py_round(gross_cents as f64 * max_possible_pct);
                    payroll_state.unclaimed_401k_match_cents += (max_match - raw_match).max(0);

                    let fixed_er = py_round(gross_cents as f64 * match_spec.employer_fixed_pct);
                    let job_tot = payroll_state.ytd_total_401k_by_job_cents.get(&job_name).copied().unwrap_or(0);
                    let room = (total_415c_cap_cents - job_tot).max(0);
                    let er_match = (raw_match + fixed_er).min(room);

                    *payroll_state.ytd_employer_match_by_job_cents.entry(job_name.clone()).or_insert(0) += er_match;
                    *payroll_state.ytd_total_401k_by_job_cents.entry(job_name.clone()).or_insert(0) += er_match;
                    if er_match > 0 {
                        let to_acc = &match_spec.to_account;
                        let next_b = balances.get(to_acc).copied().unwrap_or(0) + er_match;
                        balances.insert(to_acc.clone(), next_b);
                        ledger.append(current_date, &format!("{job_name} 401k Employer Match"), er_match, to_acc, next_b);
                    }
                }
            }
        }
    }

    let fica_wages = (gross_cents - pretax_med_cents - emp_hsa_cents - emp_fsa_cents).max(0);
    let mut ss_wage_base = tax_config
        .and_then(|t| t.ss_wage_base)
        .unwrap_or_else(|| get_table(default_tax_year()).ss_wage_base as f64);
    if let Some(ms) = macro_state {
        ss_wage_base = ms.get_indexed_limit(ss_wage_base, 500.0);
    }
    let ss_base_cents = py_round(ss_wage_base * 100.0);
    let addl_med_thresh_dollars = tax_config.map(|t| t.additional_medicare_threshold).unwrap_or(200_000.0);
    let addl_med_thresh_cents = py_round(addl_med_thresh_dollars * 100.0);
    let (_, _, total_fica_cents) = compute_fica_cents(
        fica_wages,
        payroll_state.ytd_fica_wages_cents,
        ss_base_cents,
        addl_med_thresh_cents,
    );
    payroll_state.ytd_fica_wages_cents += fica_wages;
    payroll_state.ytd_fica_withheld_cents += total_fica_cents;

    let taxable_wages = (fica_wages - trad_401k_cents).max(0);
    payroll_state.ytd_taxable_ordinary_cents += taxable_wages;

    let (fed_withheld, state_withheld) = match paycheck.withholding.mode.as_str() {
        "none" => (0, 0),
        "effective_rate" => {
            let fed = py_round(taxable_wages as f64 * paycheck.withholding.effective_federal_rate);
            let comb_state = paycheck.withholding.effective_state_rate + paycheck.withholding.local_tax_rate;
            let state = py_round(taxable_wages as f64 * comb_state);
            (fed, state)
        }
        _ => {
            let periods = infer_pay_periods(paycheck).max(1);
            let annual_proj = taxable_wages * i64::from(periods);
            let year_for_tbl = tax_config.and_then(|t| t.tax_year).unwrap_or_else(default_tax_year);
            let table = get_table(year_for_tbl);
            let status = tax_config.map(|t| t.filing_status).unwrap_or(FilingStatus::Single);
            let std_ded_dollars = tax_config
                .and_then(|t| t.standard_deduction)
                .unwrap_or_else(|| table.standard_deduction(status) as f64);
            let scale = match (macro_state, tax_config) {
                (Some(ms), None) => ms.inflation_index,
                (Some(ms), Some(tc)) if tc.index_tax_brackets => ms.inflation_index,
                _ => 1.0,
            };
            let std_ded_cents = py_round(std_ded_dollars * scale * 100.0);
            let raw_fed: Vec<TaxBracket> = tax_config
                .and_then(|t| t.federal_brackets.clone())
                .unwrap_or_else(|| table.ordinary_brackets(FilingStatus::Single).into_iter().map(|(r, t)| TaxBracket { rate: r, threshold: t }).collect());
            let fed_brackets = scale_brackets(&raw_fed, scale);
            let ann_fed = compute_progressive_tax_cents((annual_proj - std_ded_cents).max(0), &fed_brackets);
            let fed_w = py_round(ann_fed as f64 / periods as f64);

            let ann_state = if let Some(st_b) = tax_config.and_then(|t| t.state_brackets.as_ref()).filter(|b| !b.is_empty()) {
                let scaled_st = scale_brackets(st_b, scale);
                compute_progressive_tax_cents((annual_proj - std_ded_cents).max(0), &scaled_st)
            } else {
                let st_rate = tax_config.map(|t| t.state_flat_rate).unwrap_or(0.0);
                py_round(annual_proj as f64 * st_rate)
            };
            let st_w = py_round(ann_state as f64 / periods as f64);
            (fed_w, st_w)
        }
    };

    payroll_state.ytd_fed_withheld_cents += fed_withheld;
    payroll_state.ytd_state_withheld_cents += state_withheld;
    let taxes_cents = (if paycheck.withholding.include_fica { total_fica_cents } else { 0 }) + fed_withheld + state_withheld;

    let mut after_tax_roth_cents = 0;
    if let Some(ret) = &paycheck.retirement_401k {
        if ret.enabled && ret.after_tax_roth_pct > 0.0 {
            let desired = py_round(gross_cents as f64 * ret.after_tax_roth_pct);
            let job_tot = payroll_state.ytd_total_401k_by_job_cents.get(&job_name).copied().unwrap_or(0);
            let room = (total_415c_cap_cents - job_tot).max(0);
            after_tax_roth_cents = desired.min(room);
            *payroll_state.ytd_total_401k_by_job_cents.entry(job_name.clone()).or_insert(0) += after_tax_roth_cents;
            if after_tax_roth_cents > 0 {
                if let Some(roth_acc) = &ret.roth_account {
                    let next_b = balances.get(roth_acc).copied().unwrap_or(0) + after_tax_roth_cents;
                    balances.insert(roth_acc.clone(), next_b);
                    ledger.append(current_date, &format!("{job_name} Mega-Backdoor Roth 401k"), after_tax_roth_cents, roth_acc, next_b);
                }
            }
        }
    }

    let mut espp_cents = 0;
    if let Some(espp) = &paycheck.espp {
        if espp.enabled {
            espp_cents = py_round(gross_cents as f64 * espp.contribution_pct);
            *payroll_state.ytd_espp_by_job_cents.entry(job_name.clone()).or_insert(0) += espp_cents;
        }
    }

    let posttax_ded = py_round(paycheck.posttax_deductions_per_period * 100.0);
    let deductions_sum = pretax_med_cents
        + emp_hsa_cents
        + emp_fsa_cents
        + trad_401k_cents
        + taxes_cents
        + roth_401k_cents
        + after_tax_roth_cents
        + espp_cents
        + posttax_ded;
    let net_pay = (gross_cents - deductions_sum).max(0);

    if paycheck.direct_deposit.is_empty() {
        let next_b = balances.get("checking").copied().unwrap_or(0) + net_pay;
        balances.insert("checking".to_string(), next_b);
        ledger.append(current_date, &format!("{job_name} Net Pay"), net_pay, "checking", next_b);
    } else {
        let mut remaining = net_pay;
        for split in &paycheck.direct_deposit {
            let alloc = if split.remainder {
                remaining
            } else if let Some(fixed) = split.fixed {
                remaining.min(py_round(fixed * 100.0))
            } else if let Some(pct) = split.pct {
                remaining.min(py_round(net_pay as f64 * pct))
            } else {
                remaining
            };
            let next_b = balances.get(&split.to).copied().unwrap_or(0) + alloc;
            balances.insert(split.to.clone(), next_b);
            ledger.append(current_date, &format!("{job_name} Net Pay"), alloc, &split.to, next_b);
            remaining = (remaining - alloc).max(0);
        }
    }
}

pub fn process_year_end_true_up(
    paycheck: &PaycheckModel,
    current_date: NaiveDate,
    payroll_state: &mut PayrollState,
    balances: &mut HashMap<String, i64>,
    ledger: &mut Ledger,
) {
    let Some(ret) = &paycheck.retirement_401k else { return };
    let Some(match_spec) = &ret.employer_match else { return };
    if !ret.enabled || !match_spec.enabled || !match_spec.annual_true_up {
        return;
    }
    let job_name = &paycheck.name;
    let ytd_gross = payroll_state.ytd_gross_by_job_cents.get(job_name).copied().unwrap_or(0);
    if ytd_gross <= 0 {
        return;
    }
    let ytd_emp = payroll_state.ytd_emp_401k_by_job_cents.get(job_name).copied().unwrap_or(0);
    let annual_emp_pct = ytd_emp as f64 / ytd_gross as f64;
    let tiers: Vec<MatchTier> = if !match_spec.tiers.is_empty() {
        match_spec.tiers.clone()
    } else {
        vec![MatchTier { match_rate: match_spec.match_rate, band_pct: match_spec.up_to_pct }]
    };

    let mut rem_pct = annual_emp_pct;
    let mut annual_matched = 0.0;
    for t in &tiers {
        let used = rem_pct.min(t.band_pct);
        annual_matched += used * t.match_rate;
        rem_pct = (rem_pct - used).max(0.0);
    }
    let entitled = py_round(ytd_gross as f64 * annual_matched);
    let received = payroll_state.ytd_employer_match_by_job_cents.get(job_name).copied().unwrap_or(0);
    if entitled > received {
        let shortfall = entitled - received;
        let total_limit = ret.annual_total_limit.unwrap_or(get_table(default_tax_year()).limit_401k_total as f64);
        let cap = py_round(total_limit * 100.0);
        let job_tot = payroll_state.ytd_total_401k_by_job_cents.get(job_name).copied().unwrap_or(0);
        let true_up = shortfall.min((cap - job_tot).max(0));
        if true_up > 0 {
            *payroll_state.ytd_employer_match_by_job_cents.entry(job_name.clone()).or_insert(0) += true_up;
            *payroll_state.ytd_total_401k_by_job_cents.entry(job_name.clone()).or_insert(0) += true_up;
            payroll_state.unclaimed_401k_match_cents = (payroll_state.unclaimed_401k_match_cents - true_up).max(0);
            let next_b = balances.get(&match_spec.to_account).copied().unwrap_or(0) + true_up;
            balances.insert(match_spec.to_account.clone(), next_b);
            ledger.append(current_date, &format!("{job_name} 401k Employer True-Up"), true_up, &match_spec.to_account, next_b);
        }
    }
}

pub fn process_espp_purchase(
    paycheck: &PaycheckModel,
    current_date: NaiveDate,
    payroll_state: &mut PayrollState,
    balances: &mut HashMap<String, i64>,
    ledger: &mut Ledger,
) {
    let Some(espp) = &paycheck.espp else { return };
    if !espp.enabled {
        return;
    }
    let escrow = payroll_state.ytd_espp_by_job_cents.get(&paycheck.name).copied().unwrap_or(0);
    if escrow <= 0 {
        return;
    }
    let value_cents = py_round(escrow as f64 / (1.0 - espp.discount_pct));
    let next_b = balances.get(&espp.to_account).copied().unwrap_or(0) + value_cents;
    balances.insert(espp.to_account.clone(), next_b);
    ledger.append(current_date, &format!("{} ESPP Purchase", paycheck.name), value_cents, &espp.to_account, next_b);
    payroll_state.ytd_espp_by_job_cents.insert(paycheck.name.clone(), 0);
}

pub fn process_rsu_vest(
    grant: &RSUGrantModel,
    current_date: NaiveDate,
    sim_start: NaiveDate,
    payroll_state: &mut PayrollState,
    balances: &mut HashMap<String, i64>,
    ledger: &mut Ledger,
    rng: &mut SimRng,
    cost_bases: &mut HashMap<String, i64>,
) {
    let gross_cents = if let Some(amt) = &grant.gross_vest_amount {
        get_amount_cents(amt, rng)
    } else if let (Some(shares), Some(price)) = (grant.shares_per_vest, grant.initial_share_price) {
        let years_elapsed = (current_date - sim_start).num_days().max(0) as f64 / 365.25;
        let share_price = price * (1.0 + grant.growth_rate).powf(years_elapsed);
        py_round(shares * share_price * 100.0)
    } else {
        0
    };
    if gross_cents <= 0 {
        return;
    }
    let withheld = py_round(gross_cents as f64 * grant.withhold_tax_rate);
    let net_vest = gross_cents - withheld;
    payroll_state.ytd_taxable_ordinary_cents += gross_cents;
    payroll_state.ytd_fed_withheld_cents += withheld;
    let next_b = balances.get(&grant.to_account).copied().unwrap_or(0) + net_vest;
    balances.insert(grant.to_account.clone(), next_b);
    *cost_bases.entry(grant.to_account.clone()).or_insert(0) += net_vest;
    ledger.append(current_date, &format!("{} RSU Vest", grant.name), net_vest, &grant.to_account, next_b);
}

pub fn process_bonus(
    bonus: &BonusSpec,
    paycheck: &PaycheckModel,
    current_date: NaiveDate,
    sim_start: NaiveDate,
    payroll_state: &mut PayrollState,
    balances: &mut HashMap<String, i64>,
    ledger: &mut Ledger,
    tax_config: Option<&TaxConfigModel>,
    macro_state: Option<&MacroState>,
    rng: &mut SimRng,
) -> i64 {
    let job_name = &paycheck.name;
    let gross_cents = if let Some(amt) = &bonus.gross_amount {
        get_amount_cents(amt, rng)
    } else if let Some(pct) = bonus.target_pct_of_salary {
        let base_salary = resolve_annual_salary(paycheck, current_date, sim_start);
        let mult = bonus.multiplier.as_ref().map_or(1.0, |m| sample_base_dollars(m, rng));
        py_round(base_salary * pct * mult * 100.0)
    } else {
        0
    };
    if gross_cents <= 0 {
        return 0;
    }

    payroll_state.ytd_gross_cents += gross_cents;
    *payroll_state.ytd_gross_by_job_cents.entry(job_name.clone()).or_insert(0) += gross_cents;

    let mut trad_401k_cents = 0;
    let mut roth_401k_cents = 0;
    if bonus.apply_401k {
        if let Some(ret) = &paycheck.retirement_401k {
            if ret.enabled {
                let years_elapsed = (current_date.year() - sim_start.year()).max(0);
                let esc_trad = ret.traditional_pct + years_elapsed as f64 * ret.auto_escalate_pct_per_year;
                let active_trad_pct = esc_trad.min(ret.auto_escalate_max_pct);
                let desired_trad = py_round(gross_cents as f64 * active_trad_pct);
                let desired_roth = py_round(gross_cents as f64 * ret.roth_pct);

                let active_tax_year = tax_config.and_then(|t| t.tax_year).unwrap_or_else(default_tax_year);
                let table = get_table(active_tax_year);
                let mut emp_cap_d = ret.annual_employee_limit.unwrap_or(table.limit_401k_elective as f64) + ret.catch_up_limit;
                let mut total_cap_d = ret.annual_total_limit.unwrap_or(table.limit_401k_total as f64);
                if let Some(ms) = macro_state {
                    emp_cap_d = ms.get_indexed_limit(emp_cap_d, 500.0);
                    total_cap_d = ms.get_indexed_limit(total_cap_d, 500.0);
                }
                let emp_room = (py_round(emp_cap_d * 100.0) - payroll_state.ytd_emp_401k_cents).max(0);
                let job_tot = payroll_state.ytd_total_401k_by_job_cents.get(job_name).copied().unwrap_or(0);
                let room_415c = (py_round(total_cap_d * 100.0) - job_tot).max(0);
                let eff_room = emp_room.min(room_415c).min(gross_cents);
                trad_401k_cents = desired_trad.min(eff_room);
                roth_401k_cents = desired_roth.min(eff_room - trad_401k_cents);
                let added = trad_401k_cents + roth_401k_cents;
                payroll_state.ytd_emp_401k_cents += added;
                *payroll_state.ytd_emp_401k_by_job_cents.entry(job_name.clone()).or_insert(0) += added;
                payroll_state.ytd_total_401k_by_job_cents.insert(job_name.clone(), job_tot + added);

                if trad_401k_cents > 0 {
                    if let Some(trad_acc) = &ret.traditional_account {
                        let next_b = balances.get(trad_acc).copied().unwrap_or(0) + trad_401k_cents;
                        balances.insert(trad_acc.clone(), next_b);
                        ledger.append(current_date, &format!("{job_name} Bonus 401k Traditional"), trad_401k_cents, trad_acc, next_b);
                    }
                }
                if roth_401k_cents > 0 {
                    if let Some(roth_acc) = &ret.roth_account {
                        let next_b = balances.get(roth_acc).copied().unwrap_or(0) + roth_401k_cents;
                        balances.insert(roth_acc.clone(), next_b);
                        ledger.append(current_date, &format!("{job_name} Bonus 401k Roth"), roth_401k_cents, roth_acc, next_b);
                    }
                }
            }
        }
    }

    let mut ss_wage_base = tax_config
        .and_then(|t| t.ss_wage_base)
        .unwrap_or_else(|| get_table(default_tax_year()).ss_wage_base as f64);
    if let Some(ms) = macro_state {
        ss_wage_base = ms.get_indexed_limit(ss_wage_base, 500.0);
    }
    let ss_base_cents = py_round(ss_wage_base * 100.0);
    let addl_med = py_round(tax_config.map(|t| t.additional_medicare_threshold).unwrap_or(200_000.0) * 100.0);
    let (_, _, total_fica) = compute_fica_cents(gross_cents, payroll_state.ytd_fica_wages_cents, ss_base_cents, addl_med);
    payroll_state.ytd_fica_wages_cents += gross_cents;
    payroll_state.ytd_fica_withheld_cents += total_fica;

    let taxable_bonus = (gross_cents - trad_401k_cents).max(0);
    payroll_state.ytd_taxable_ordinary_cents += taxable_bonus;
    let fed_w = py_round(taxable_bonus as f64 * bonus.supplemental_federal_rate);
    payroll_state.ytd_fed_withheld_cents += fed_w;

    let net_bonus = (gross_cents - (total_fica + fed_w + trad_401k_cents + roth_401k_cents)).max(0);
    let target_acc = paycheck.direct_deposit.first().map(|d| d.to.as_str()).unwrap_or("checking");
    let next_b = balances.get(target_acc).copied().unwrap_or(0) + net_bonus;
    balances.insert(target_acc.to_string(), next_b);
    ledger.append(current_date, &format!("{job_name} Bonus: {}", bonus.name), net_bonus, target_acc, next_b);
    net_bonus
}
