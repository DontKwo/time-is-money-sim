pub mod accounts;
pub mod amounts;
pub mod analytics;
pub mod api;
pub mod charts;
pub mod debt;
pub mod engine;
pub mod events;
#[cfg(not(target_arch = "wasm32"))]
pub mod export;
pub mod goals;
pub mod insurance;
pub mod ledger;
pub mod macro_model;
pub mod palette;
pub mod payroll;
pub mod policies;
pub mod real_estate;
pub mod rmd;
pub mod rng;
pub mod schedule;
pub mod social_security;
pub mod tax_tables;
pub mod taxes;
pub mod types;
pub mod validation;

/// Round using round-half-to-even parity matching Python `round()`.
pub fn py_round(val: f64) -> i64 {
    val.round_ties_even() as i64
}

/// Round floating value to N decimal places using round-half-to-even.
pub fn py_round_dp(val: f64, decimals: i32) -> f64 {
    let scale = 10_f64.powi(decimals);
    let scaled = val * scale;
    scaled.round_ties_even() / scale
}

/// Convert integer cents to rounded 2-decimal dollars.
pub fn cents_to_dollars(cents: i64) -> f64 {
    cents as f64 / 100.0
}

pub use analytics::{
    compare_scenarios, run_batch, run_historical_backtest, run_monte_carlo,
    run_sensitivity_analysis, run_sensitivity_grid, simulate_historical_crisis,
    BacktestCohort, BacktestResult, BatchRow, ComparisonResult, ComparisonRow,
    CrisisSummary, MonteCarloResult, SensitivityResult, SensitivityRow,
};
pub use engine::{run_simulation, run_simulation_cancellable, SimError};
pub use ledger::{DailyRecord, GoalResult, Ledger, LedgerRecord, Metrics};
pub use types::{
    apply_cli_overrides, default_scenario_titles, embedded_default_yaml, embedded_scenario_yaml,
    list_bundled_scenarios, load_scenario_from_path, parse_scenario_yaml, ScenarioModel,
};
pub use validation::validate_scenario_yaml_str;
