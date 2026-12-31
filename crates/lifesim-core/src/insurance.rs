use crate::py_round;

/// Pure level-premium term life insurance specification.
#[derive(Debug, Clone)]
pub struct TermLifePolicy {
    pub coverage_cents: i64,
    pub annual_premium_cents: i64,
    pub term_years: i32,
}

impl TermLifePolicy {
    /// Compute fixed monthly premium in cents.
    pub fn calc_monthly_premium_cents(&self) -> i64 {
        py_round(self.annual_premium_cents as f64 / 12.0)
    }
}

/// Income-replacement disability insurance policy.
#[derive(Debug, Clone)]
pub struct DisabilityPolicy {
    pub replacement_pct: f64,
    pub waiting_period_days: i32,
    pub benefit_period_years: i32,
    pub monthly_premium_cents: i64,
}

impl DisabilityPolicy {
    /// Compute monthly tax-free disability payout capped at 100% gross pay.
    pub fn calc_monthly_benefit_cents(&self, gross_monthly_cents: i64) -> i64 {
        let clamped_pct = self.replacement_pct.clamp(0.0, 1.0);
        py_round(gross_monthly_cents as f64 * clamped_pct)
    }
}
