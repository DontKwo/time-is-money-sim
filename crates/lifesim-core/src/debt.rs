use crate::py_round;

/// Calculate income-driven student loan monthly payment in cents.
pub fn calc_idr_monthly_payment(
    annual_agi_cents: i64,
    family_size: i32,
    plan_pct: f64,
    poverty_pct: f64,
) -> i64 {
    let base_poverty_cents = 15_060 * 100;
    let extra_member_cents = (family_size - 1).max(0) as i64 * (5_380 * 100);
    let poverty_line_cents = base_poverty_cents + extra_member_cents;
    let protected_cents = py_round(poverty_line_cents as f64 * poverty_pct);
    let discretionary_cents = (annual_agi_cents - protected_cents).max(0);
    let annual_payment_cents = py_round(discretionary_cents as f64 * plan_pct);
    py_round(annual_payment_cents as f64 / 12.0)
}
