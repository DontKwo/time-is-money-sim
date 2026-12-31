use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::py_round;
use crate::rng::SimRng;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct InflationModel {
    pub rate: f64,
    pub volatility: f64,
    pub index_irs_limits: bool,
}

impl Default for InflationModel {
    fn default() -> Self {
        Self {
            rate: 0.0,
            volatility: 0.0,
            index_irs_limits: true,
        }
    }
}

/// Stateful macroeconomic tracker for inflation indexing and currency conversion.
#[derive(Debug, Clone)]
pub struct MacroState {
    pub model: InflationModel,
    pub sim_start: NaiveDate,
    pub macro_rng: SimRng,
    pub inflation_index: f64,
    pub current_annual_inflation: f64,
    pub exchange_rates: HashMap<String, f64>,
}

impl MacroState {
    pub fn new(model: InflationModel, sim_start: NaiveDate, rng: SimRng) -> Self {
        let mut rates = HashMap::new();
        rates.insert("USD".to_string(), 1.0);
        let init_rate = model.rate;
        Self {
            model,
            sim_start,
            macro_rng: rng,
            inflation_index: 1.0,
            current_annual_inflation: init_rate,
            exchange_rates: rates,
        }
    }

    /// Compound cumulative CPI factor over one simulated day.
    pub fn advance_day(&mut self, current_date: NaiveDate) {
        if current_date > self.sim_start {
            if self.model.volatility > 0.0 && current_date.format("%m-%d").to_string() == "01-01" {
                let drawn = self.macro_rng.normal(self.model.rate, self.model.volatility);
                self.current_annual_inflation = drawn.max(-0.10);
            }
            let daily_factor = (1.0 + self.current_annual_inflation).powf(1.0 / 365.25);
            self.inflation_index *= daily_factor;
        }
    }

    /// Inflate IRS statutory dollar caps rounded down to IRS step increments.
    pub fn get_indexed_limit(&self, base_limit_dollars: f64, round_step: f64) -> f64 {
        if !self.model.index_irs_limits || self.inflation_index <= 1.0 {
            return base_limit_dollars;
        }
        let inflated = base_limit_dollars * self.inflation_index;
        if round_step > 0.0 {
            return (inflated / round_step).floor() * round_step;
        }
        inflated
    }

    /// Convert cents between currency codes using configured exchange rates.
    pub fn convert_currency(&self, amount_cents: i64, from_curr: &str, to_curr: &str) -> i64 {
        if from_curr == to_curr {
            return amount_cents;
        }
        let from_rate = *self.exchange_rates.get(from_curr).unwrap_or(&1.0);
        let to_rate = *self.exchange_rates.get(to_curr).unwrap_or(&1.0);
        let usd_equivalent = amount_cents as f64 / from_rate;
        py_round(usd_equivalent * to_rate)
    }
}
