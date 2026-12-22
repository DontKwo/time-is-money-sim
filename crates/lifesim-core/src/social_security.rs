use crate::py_round;
use crate::tax_tables::{get_table, FilingStatus};

/// Calculate Primary Insurance Amount (monthly cents at Full Retirement Age).
pub fn calc_pia_cents(aime_cents: i64, tax_year: i32) -> i64 {
    if aime_cents <= 0 {
        return 0;
    }
    let table = get_table(tax_year);
    let bend1_cents = table.ss_bend1 * 100;
    let bend2_cents = table.ss_bend2 * 100;

    let tranche1 = aime_cents.min(bend1_cents);
    let tranche2 = (aime_cents - bend1_cents).max(0).min(bend2_cents - bend1_cents);
    let tranche3 = (aime_cents - bend2_cents).max(0);

    let pia_float = (tranche1 as f64 * 0.90) + (tranche2 as f64 * 0.32) + (tranche3 as f64 * 0.15);
    py_round(pia_float)
}

/// Compute SSA early reduction or delayed retirement credit multiplier.
pub fn calc_claiming_multiplier(claiming_age_months: i32, fra_months: i32) -> f64 {
    let diff = claiming_age_months - fra_months;
    if diff == 0 {
        return 1.0;
    }
    if diff < 0 {
        let early_months = -diff;
        let first_36 = early_months.min(36);
        let beyond_36 = (early_months - 36).max(0);
        let reduction = (first_36 as f64 * (5.0 / 9.0) * 0.01) + (beyond_36 as f64 * (5.0 / 12.0) * 0.01);
        return (1.0 - reduction).max(0.0);
    }
    let delayed_months = diff.min(36);
    let credit = delayed_months as f64 * (2.0 / 3.0) * 0.01;
    1.0 + credit
}

/// Compute IRS taxable portion (up to 85%) of annual Social Security benefits.
pub fn calc_taxable_benefits_cents(
    annual_ss_cents: i64,
    other_magi_cents: i64,
    filing_status: FilingStatus,
) -> i64 {
    if annual_ss_cents <= 0 {
        return 0;
    }
    let half_ss = py_round(annual_ss_cents as f64 * 0.5);
    let provisional = other_magi_cents + half_ss;

    let (base1, base2) = match filing_status {
        FilingStatus::MarriedJoint => (32_000 * 100, 44_000 * 100),
        FilingStatus::MarriedSeparate => (0, 0),
        _ => (25_000 * 100, 34_000 * 100),
    };

    if provisional <= base1 {
        return 0;
    }
    if provisional <= base2 {
        let excess1 = py_round((provisional - base1) as f64 * 0.5);
        return excess1.min(half_ss);
    }
    let tranche1 = py_round(((base2 - base1) as f64 * 0.5).min(half_ss as f64));
    let excess2 = py_round((provisional - base2) as f64 * 0.85);
    let candidate = excess2 + tranche1;
    let max_taxable = py_round(annual_ss_cents as f64 * 0.85);
    candidate.min(max_taxable)
}
