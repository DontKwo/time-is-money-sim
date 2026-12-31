use crate::{py_round, py_round_dp};
use crate::tax_tables::{default_tax_year, get_table, FilingStatus};
use crate::types::{TaxBracket, TaxConfigModel};

/// Track annual realized taxable income, withholding, and capital gains buckets.
#[derive(Debug, Clone)]
pub struct YearTaxAccumulator {
    pub tax_year: i32,
    pub ytd_ordinary_income_cents: i64,
    pub ytd_taxable_interest_cents: i64,
    pub ytd_taxable_ss_cents: i64,
    pub ytd_qualified_dividends_cents: i64,
    pub ytd_ltcg_cents: i64,
    pub ytd_stcg_cents: i64,
    pub ytd_pretax_401k_cents: i64,
    pub ytd_hsa_cents: i64,
    pub ytd_fsa_cents: i64,
    pub ytd_mortgage_interest_cents: i64,
    pub ytd_property_tax_cents: i64,
    pub ytd_traditional_ira_deductible_cents: i64,
    pub ytd_529_non_qualified_earnings_cents: i64,
    pub ytd_charity_cents: i64,
    pub ytd_student_loan_interest_cents: i64,
    pub ytd_state_deductible_contributions_cents: i64,
    pub ytd_fed_withheld_cents: i64,
    pub ytd_state_withheld_cents: i64,
    pub ytd_fica_wages_cents: i64,
    pub ytd_fica_withheld_cents: i64,
    pub ytd_estimated_tax_paid_cents: i64,
}

impl YearTaxAccumulator {
    pub fn new(tax_year: i32) -> Self {
        Self {
            tax_year,
            ytd_ordinary_income_cents: 0,
            ytd_taxable_interest_cents: 0,
            ytd_taxable_ss_cents: 0,
            ytd_qualified_dividends_cents: 0,
            ytd_ltcg_cents: 0,
            ytd_stcg_cents: 0,
            ytd_pretax_401k_cents: 0,
            ytd_hsa_cents: 0,
            ytd_fsa_cents: 0,
            ytd_mortgage_interest_cents: 0,
            ytd_property_tax_cents: 0,
            ytd_traditional_ira_deductible_cents: 0,
            ytd_529_non_qualified_earnings_cents: 0,
            ytd_charity_cents: 0,
            ytd_student_loan_interest_cents: 0,
            ytd_state_deductible_contributions_cents: 0,
            ytd_fed_withheld_cents: 0,
            ytd_state_withheld_cents: 0,
            ytd_fica_wages_cents: 0,
            ytd_fica_withheld_cents: 0,
            ytd_estimated_tax_paid_cents: 0,
        }
    }
}

/// Compute period Social Security and Medicare payroll tax withholding in cents.
pub fn compute_fica_cents(
    period_gross_cents: i64,
    ytd_fica_wages_cents: i64,
    ss_wage_base_cents: i64,
    additional_medicare_threshold_cents: i64,
) -> (i64, i64, i64) {
    if period_gross_cents <= 0 {
        return (0, 0, 0);
    }
    let remaining_ss_room = (ss_wage_base_cents - ytd_fica_wages_cents).max(0);
    let ss_taxable = period_gross_cents.min(remaining_ss_room);
    let ss_tax_cents = py_round(ss_taxable as f64 * 0.062);

    let new_ytd_wages = ytd_fica_wages_cents + period_gross_cents;
    let base_med = py_round(period_gross_cents as f64 * 0.0145);
    let addl_med = if new_ytd_wages > additional_medicare_threshold_cents {
        let subject_floor = ytd_fica_wages_cents.max(additional_medicare_threshold_cents);
        let addl_taxable = new_ytd_wages - subject_floor;
        py_round(addl_taxable as f64 * 0.009)
    } else {
        0
    };
    let med_tax_cents = base_med + addl_med;
    (ss_tax_cents, med_tax_cents, ss_tax_cents + med_tax_cents)
}

/// Compute progressive marginal tax in cents over (rate, floor_dollars) brackets.
pub fn compute_progressive_tax_cents(taxable_cents: i64, brackets: &[TaxBracket]) -> i64 {
    if taxable_cents <= 0 || brackets.is_empty() {
        return 0;
    }
    let mut sorted = brackets.to_vec();
    sorted.sort_by(|a, b| a.threshold.partial_cmp(&b.threshold).unwrap_or(std::cmp::Ordering::Equal));

    let mut total_tax_cents = 0;
    for i in 0..sorted.len() {
        let floor_cents = py_round(sorted[i].threshold * 100.0);
        if taxable_cents <= floor_cents {
            continue;
        }
        let taxable_chunk = if i + 1 < sorted.len() {
            let ceiling_cents = py_round(sorted[i + 1].threshold * 100.0);
            taxable_cents.min(ceiling_cents) - floor_cents
        } else {
            taxable_cents - floor_cents
        };
        total_tax_cents += py_round(taxable_chunk as f64 * sorted[i].rate);
    }
    total_tax_cents
}

/// Compute stacked long-term capital gains tax on top of ordinary taxable income.
pub fn compute_ltcg_tax_cents(ordinary_taxable_cents: i64, ltcg_cents: i64, ltcg_brackets: &[TaxBracket]) -> i64 {
    if ltcg_cents <= 0 || ltcg_brackets.is_empty() {
        return 0;
    }
    let mut sorted = ltcg_brackets.to_vec();
    sorted.sort_by(|a, b| a.threshold.partial_cmp(&b.threshold).unwrap_or(std::cmp::Ordering::Equal));

    let stack_start = ordinary_taxable_cents.max(0);
    let stack_end = stack_start + ltcg_cents;
    let mut total_tax_cents = 0;
    for i in 0..sorted.len() {
        let floor_cents = py_round(sorted[i].threshold * 100.0);
        if stack_end <= floor_cents {
            continue;
        }
        let bracket_end = if i + 1 < sorted.len() {
            let ceiling_cents = py_round(sorted[i + 1].threshold * 100.0);
            stack_end.min(ceiling_cents)
        } else {
            stack_end
        };
        let bracket_start = stack_start.max(floor_cents);
        if bracket_end > bracket_start {
            total_tax_cents += py_round((bracket_end - bracket_start) as f64 * sorted[i].rate);
        }
    }
    total_tax_cents
}

/// Scale bracket dollar thresholds by inflation index.
pub fn scale_brackets(brackets: &[TaxBracket], scale: f64) -> Vec<TaxBracket> {
    if scale <= 0.0 || (scale - 1.0).abs() < 1e-12 {
        return brackets.to_vec();
    }
    brackets
        .iter()
        .map(|b| TaxBracket {
            rate: b.rate,
            threshold: py_round_dp(b.threshold * scale, 2),
        })
        .collect()
}

/// Compute net April tax settlement (positive = owe, negative = refund) matching IRS rules.
pub fn compute_april_settlement_cents(
    acc: &YearTaxAccumulator,
    tax_cfg: &TaxConfigModel,
    macro_inflation_index: f64,
) -> (i64, i64, i64) {
    let active_year = tax_cfg.tax_year.unwrap_or(acc.tax_year);
    let table = get_table(active_year);
    let scale = if tax_cfg.index_tax_brackets && macro_inflation_index > 0.0 {
        macro_inflation_index
    } else {
        1.0
    };

    let std_ded_dollars = tax_cfg
        .standard_deduction
        .unwrap_or_else(|| table.standard_deduction(tax_cfg.filing_status) as f64);
    let std_ded_cents = py_round(std_ded_dollars * scale * 100.0);

    let salt_cap_cents = tax_cfg.salt_cap.map(|c| py_round(c * 100.0)).unwrap_or_else(|| table.salt_cap_for(tax_cfg.filing_status) * 100);
    let allowable_salt = salt_cap_cents.min(acc.ytd_property_tax_cents);
    let itemized = acc.ytd_mortgage_interest_cents + allowable_salt;
    let deductions_cents = std_ded_cents.max(itemized) + acc.ytd_traditional_ira_deductible_cents;

    let ordinary_gross = acc.ytd_ordinary_income_cents + acc.ytd_taxable_interest_cents + acc.ytd_529_non_qualified_earnings_cents;
    let taxable_ordinary = (ordinary_gross - deductions_cents).max(0);

    let raw_fed_brackets = tax_cfg.federal_brackets.clone().unwrap_or_else(|| {
        table
            .ordinary_brackets(tax_cfg.filing_status)
            .into_iter()
            .map(|(r, t)| TaxBracket { rate: r, threshold: t })
            .collect()
    });
    let fed_brackets = scale_brackets(&raw_fed_brackets, scale);
    let fed_ord_tax = compute_progressive_tax_cents(taxable_ordinary, &fed_brackets);

    let total_ltcg_cents = acc.ytd_ltcg_cents + acc.ytd_qualified_dividends_cents;
    let raw_ltcg_brackets = tax_cfg.ltcg_brackets.clone().unwrap_or_else(|| {
        table
            .ltcg_brackets(tax_cfg.filing_status)
            .into_iter()
            .map(|(r, t)| TaxBracket { rate: r, threshold: t })
            .collect()
    });
    let ltcg_brackets = scale_brackets(&raw_ltcg_brackets, scale);
    let fed_ltcg_tax = compute_ltcg_tax_cents(taxable_ordinary, total_ltcg_cents, &ltcg_brackets);

    let penalty_529 = py_round(acc.ytd_529_non_qualified_earnings_cents as f64 * 0.10);
    let total_fed_tax = fed_ord_tax + fed_ltcg_tax + penalty_529;

    let combined_state_taxable = (taxable_ordinary + total_ltcg_cents - acc.ytd_state_deductible_contributions_cents).max(0);
    let total_state_tax = if let Some(st_b) = &tax_cfg.state_brackets {
        if !st_b.is_empty() {
            let scaled = scale_brackets(st_b, scale);
            compute_progressive_tax_cents(combined_state_taxable, &scaled)
        } else {
            py_round(combined_state_taxable as f64 * tax_cfg.state_flat_rate)
        }
    } else {
        py_round(combined_state_taxable as f64 * tax_cfg.state_flat_rate)
    };

    let total_withheld = acc.ytd_fed_withheld_cents + acc.ytd_state_withheld_cents;
    let total_owed = total_fed_tax + total_state_tax;
    let net_settlement = total_owed - total_withheld;
    (total_fed_tax, total_state_tax, net_settlement)
}

/// Calculate ACA Section 36B premium tax credit.
pub fn calc_aca_premium_tax_credit(
    magi_cents: i64,
    household_fpl_cents: i64,
    benchmark_silver_annual_cents: i64,
) -> i64 {
    if household_fpl_cents <= 0 {
        return 0;
    }
    let fpl_pct = magi_cents as f64 / household_fpl_cents as f64;
    if !(1.0..=4.0).contains(&fpl_pct) {
        return 0;
    }
    let expected_pct = 0.02 + 0.025 * (fpl_pct - 1.0);
    let expected_contrib = py_round(magi_cents as f64 * expected_pct);
    (benchmark_silver_annual_cents - expected_contrib).max(0)
}

/// Return tax year for fallback callers.
pub fn fallback_tax_year() -> i32 {
    let _ = FilingStatus::Single;
    default_tax_year()
}
