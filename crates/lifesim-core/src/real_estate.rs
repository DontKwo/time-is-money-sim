use crate::py_round;

/// Fixed-rate mortgage and amortizing loan schedule helper.
pub struct MortgageSchedule;

impl MortgageSchedule {
    /// Compute standard level monthly principal-plus-interest payment in cents.
    pub fn calc_monthly_payment(principal_cents: i64, apr: f64, term_months: i32) -> i64 {
        if term_months <= 0 || principal_cents <= 0 {
            return 0;
        }
        let monthly_rate = apr / 12.0;
        if monthly_rate <= 0.0 {
            return py_round(principal_cents as f64 / term_months as f64);
        }
        let factor = (1.0 + monthly_rate).powi(term_months);
        let num = principal_cents as f64 * (monthly_rate * factor);
        let denom = factor - 1.0;
        py_round(num / denom)
    }

    /// Split a scheduled payment into (interest_cents, principal_cents).
    pub fn amortize_payment(balance_cents: i64, apr: f64, payment_cents: i64) -> (i64, i64) {
        if balance_cents >= 0 {
            return (0, 0);
        }
        let principal_owed = -balance_cents;
        let monthly_rate = apr / 12.0;
        let interest_cents = py_round(principal_owed as f64 * monthly_rate);
        let principal_paid_cents = payment_cents.min(principal_owed + interest_cents);
        let net_principal_reduction = (principal_paid_cents - interest_cents).max(0);
        (interest_cents, net_principal_reduction)
    }
}
