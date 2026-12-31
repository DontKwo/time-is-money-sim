use chrono::{Datelike, Duration, NaiveDate};
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;
use std::sync::atomic::AtomicBool;

#[cfg(not(target_arch = "wasm32"))]
use rayon::prelude::*;

use crate::accounts::is_investment_kind;
use crate::engine::{run_simulation, run_simulation_cancellable, SimError};
use crate::ledger::{deflate_daily_records, Metrics};
use crate::py_round_dp;
use crate::types::{load_scenario_from_path, RateStepModel, ScenarioModel};

pub const HISTORICAL_DATA_SOURCE: &str =
    "NYU Stern Historical Returns on Stocks, Bonds and Bills (Aswath Damodaran, 1928-2025)";

pub const HISTORICAL_ANNUAL_RETURNS: [(i32, f64, f64); 98] = [
    (1928, 0.4381, 0.0084), (1929, -0.0830, 0.0420), (1930, -0.2512, 0.0454), (1931, -0.4384, -0.0256),
    (1932, -0.0864, 0.0879), (1933, 0.4998, 0.0186), (1934, -0.0119, 0.0796), (1935, 0.4674, 0.0447),
    (1936, 0.3194, 0.0502), (1937, -0.3534, 0.0138), (1938, 0.2928, 0.0421), (1939, -0.0110, 0.0441),
    (1940, -0.1067, 0.0540), (1941, -0.1277, -0.0202), (1942, 0.1917, 0.0229), (1943, 0.2538, 0.0195),
    (1944, 0.1974, 0.0205), (1945, 0.3644, 0.0396), (1946, -0.0807, 0.0312), (1947, 0.0571, 0.0096),
    (1948, 0.0550, 0.0250), (1949, 0.1879, 0.0488), (1950, 0.3171, -0.0035), (1951, 0.2402, -0.0102),
    (1952, 0.1837, 0.0177), (1953, -0.0099, 0.0502), (1954, 0.5262, 0.0332), (1955, 0.3156, -0.0231),
    (1956, 0.0656, -0.0271), (1957, -0.1078, 0.0684), (1958, 0.4372, -0.0492), (1959, 0.1196, -0.0269),
    (1960, 0.0047, 0.1287), (1961, 0.2689, -0.0107), (1962, -0.0873, 0.0558), (1963, 0.2280, 0.0163),
    (1964, 0.1648, 0.0373), (1965, 0.1245, 0.0065), (1966, -0.1006, 0.0337), (1967, 0.2399, -0.0413),
    (1968, 0.1106, 0.0276), (1969, -0.0850, -0.0501), (1970, 0.0401, 0.1648), (1971, 0.1431, 0.0578),
    (1972, 0.1898, 0.0238), (1973, -0.1466, 0.0347), (1974, -0.2647, 0.0105), (1975, 0.3720, 0.0140),
    (1976, 0.2393, 0.1658), (1977, -0.0718, 0.0109), (1978, 0.0656, -0.0113), (1979, 0.1844, -0.0121),
    (1980, 0.3250, -0.0299), (1981, -0.0491, 0.0835), (1982, 0.2155, 0.3281), (1983, 0.2256, 0.0148),
    (1984, 0.0615, 0.1495), (1985, 0.3173, 0.2571), (1986, 0.1867, 0.2295), (1987, 0.0581, -0.0361),
    (1988, 0.1661, 0.0887), (1989, 0.3169, 0.1884), (1990, -0.0310, 0.0636), (1991, 0.3047, 0.1542),
    (1992, 0.0762, 0.0767), (1993, 0.1008, 0.1434), (1994, 0.0132, -0.0804), (1995, 0.3758, 0.2351),
    (1996, 0.2268, -0.0099), (1997, 0.3310, 0.1059), (1998, 0.2834, 0.1492), (1999, 0.2089, -0.0825),
    (2000, -0.0903, 0.1756), (2001, -0.1185, 0.0556), (2002, -0.2197, 0.1512), (2003, 0.2836, 0.0038),
    (2004, 0.1074, 0.0928), (2005, 0.0483, 0.0285), (2006, 0.1561, 0.0207), (2007, 0.0548, 0.1021),
    (2008, -0.3655, 0.2010), (2009, 0.2594, -0.1112), (2010, 0.1482, 0.0846), (2011, 0.0210, 0.1604),
    (2012, 0.1589, 0.0297), (2013, 0.3215, -0.0910), (2014, 0.1352, 0.1075), (2015, 0.0138, 0.0126),
    (2016, 0.1193, 0.0069), (2017, 0.2183, 0.0230), (2018, -0.0438, 0.0179), (2019, 0.3149, 0.0964),
    (2020, 0.1802, 0.1133), (2021, 0.2847, -0.0442), (2022, -0.1804, -0.1783), (2023, 0.2606, 0.0388),
    (2024, 0.2488, -0.0164), (2025, 0.1778, 0.0780),
];

fn crisis_sequence(crisis_type: &str) -> Result<Vec<(i64, f64, f64)>, String> {
    match crisis_type {
        "1929_depression" => Ok(vec![
            (365, -0.119, 0.25), (365, -0.251, 0.35), (365, -0.438, 0.40), (365, -0.082, 0.30),
        ]),
        "1973_stagflation" => Ok(vec![
            (365, -0.147, 0.20), (365, -0.265, 0.25), (365, 0.372, 0.15),
        ]),
        "2000_dotcom" => Ok(vec![
            (365, -0.091, 0.20), (365, -0.119, 0.25), (365, -0.221, 0.30),
        ]),
        "2008_gfc" => Ok(vec![
            (365, -0.385, 0.45), (365, 0.265, 0.20), (365, 0.151, 0.15),
        ]),
        _ => Err(format!("Unknown crisis_type: {crisis_type}")),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrisisSummary {
    pub crisis_type: String,
    pub days_simulated: usize,
    pub start_net_worth: f64,
    pub end_net_worth: f64,
    pub max_drawdown_pct: f64,
    pub is_bankrupt: bool,
}

/// Replay a multi-year historical crash sequence onto investment accounts.
pub fn simulate_historical_crisis(scenario: &ScenarioModel, crisis_type: &str) -> Result<CrisisSummary, String> {
    let sequence = crisis_sequence(crisis_type)?;
    let mut crisis_scenario = scenario.clone();
    for acc in crisis_scenario.accounts.values_mut() {
        if is_investment_kind(&acc.kind) && acc.kind != "college_529" {
            acc.rate_steps.clear();
            let mut cur_start = crisis_scenario.start;
            for &(dur_days, rate, vol) in &sequence {
                let end_d = cur_start + Duration::days(dur_days - 1);
                acc.rate_steps.push(RateStepModel {
                    start: cur_start,
                    end: Some(end_d),
                    rate,
                    volatility: Some(vol),
                });
                cur_start = end_d + Duration::days(1);
            }
            acc.rate_steps.push(RateStepModel {
                start: cur_start,
                end: None,
                rate: acc.expected_return.unwrap_or(acc.annual_growth_rate),
                volatility: Some(acc.volatility),
            });
        }
    }
    let ledger = run_simulation(&crisis_scenario, false).map_err(|e| e.to_string())?;
    let start_nw = ledger.daily_records.first().map(|r| r.total_net_worth).unwrap_or(0.0);
    let end_nw = ledger.daily_records.last().map(|r| r.total_net_worth).unwrap_or(0.0);
    let mut peak = start_nw;
    let mut max_dd = 0.0;
    for r in &ledger.daily_records {
        if r.total_net_worth > peak {
            peak = r.total_net_worth;
        }
        let dd = if peak > 0.0 { (peak - r.total_net_worth) / peak } else { 0.0 };
        if dd > max_dd {
            max_dd = dd;
        }
    }
    Ok(CrisisSummary {
        crisis_type: crisis_type.to_string(),
        days_simulated: ledger.daily_records.len(),
        start_net_worth: start_nw,
        end_net_worth: end_nw,
        max_drawdown_pct: max_dd * 100.0,
        is_bankrupt: end_nw < 0.0,
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonteCarloGoalStat {
    pub name: String,
    pub prob_achieved: f64,
    pub median_achieved_date: Option<String>,
    pub median_days_to_achieve: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonteCarloResult {
    pub num_runs: usize,
    pub days: usize,
    pub dates: Vec<NaiveDate>,
    pub net_worth_percentiles: BTreeMap<String, Vec<f64>>,
    pub liquid_net_worth_percentiles: BTreeMap<String, Vec<f64>>,
    pub prob_ever_overdrawn: f64,
    pub prob_negative_ending_net_worth: f64,
    pub min_checking_p5: f64,
    pub goal_stats: Vec<MonteCarloGoalStat>,
}

fn calc_percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    if sorted.len() == 1 {
        return sorted[0];
    }
    let idx = (p / 100.0) * (sorted.len() - 1) as f64;
    let lo = idx.floor() as usize;
    let hi = idx.ceil() as usize;
    let frac = idx - lo as f64;
    sorted[lo] + (sorted[hi] - sorted[lo]) * frac
}

struct TrialOutput {
    dates: Vec<NaiveDate>,
    nw: Vec<f64>,
    liquid: Vec<f64>,
    lowest_checking: f64,
    ever_overdrawn: bool,
    goals: Vec<(String, bool, Option<i64>)>,
}

fn execute_mc_trial(
    scenario: &ScenarioModel,
    trial_index: usize,
    trial_seed: i64,
    real_dollars: bool,
    total_days: usize,
    cancel_flag: Option<&AtomicBool>,
) -> Result<TrialOutput, SimError> {
    let mut trial = scenario.clone();
    trial.seed = Some(trial_seed);
    let mut ledger = run_simulation_cancellable(&trial, false, cancel_flag)?;
    if real_dollars {
        ledger.daily_records = deflate_daily_records(&ledger.daily_records, &ledger.inflation_indices);
    }
    let recs = &ledger.daily_records[..ledger.daily_records.len().min(total_days)];
    let mut nw = Vec::with_capacity(recs.len());
    let mut liquid = Vec::with_capacity(recs.len());
    let mut dates = if trial_index == 0 { Vec::with_capacity(recs.len()) } else { Vec::new() };

    let has_chk = recs.first().map_or(false, |r| r.accounts.contains_key("checking"));
    let mut lowest_chk = if has_chk {
        recs.first().and_then(|r| r.accounts.get("checking")).copied().unwrap_or(0.0)
    } else {
        0.0
    };
    let mut ever_overdrawn = false;

    for r in recs {
        if trial_index == 0 {
            dates.push(r.date);
        }
        nw.push(r.total_net_worth);
        liquid.push(r.liquid_net_worth);
        if has_chk {
            let chk = r.accounts.get("checking").copied().unwrap_or(0.0);
            if chk < lowest_chk {
                lowest_chk = chk;
            }
            if chk < 0.0 {
                ever_overdrawn = true;
            }
        }
    }
    let goals = ledger
        .goal_results
        .into_iter()
        .map(|g| (g.name, g.achieved, g.days_to_achieve))
        .collect();
    Ok(TrialOutput {
        dates,
        nw,
        liquid,
        lowest_checking: lowest_chk,
        ever_overdrawn,
        goals,
    })
}

/// Run seeded Monte Carlo simulation across parallel threads on native or single-threaded on WASM.
pub fn run_monte_carlo(
    scenario: &ScenarioModel,
    num_runs: usize,
    real_dollars: bool,
    cancel_flag: Option<&AtomicBool>,
) -> Result<MonteCarloResult, SimError> {
    let base_seed = scenario.seed.unwrap_or(42);
    let total_days = scenario.days.unwrap_or(1).max(1) as usize;
    let runs = num_runs.max(1);

    let trial_results: Vec<TrialOutput> = {
        #[cfg(not(target_arch = "wasm32"))]
        {
            (0..runs)
                .into_par_iter()
                .map(|idx| {
                    let seed = (base_seed + (idx as i64) * 10_007) % (1_i64 << 31);
                    execute_mc_trial(scenario, idx, seed, real_dollars, total_days, cancel_flag)
                })
                .collect::<Result<Vec<_>, _>>()?
        }
        #[cfg(target_arch = "wasm32")]
        {
            let mut vec = Vec::with_capacity(runs);
            for idx in 0..runs {
                let seed = (base_seed + (idx as i64) * 10_007) % (1_i64 << 31);
                vec.push(execute_mc_trial(scenario, idx, seed, real_dollars, total_days, cancel_flag)?);
            }
            vec
        }
    };

    let mut dates = Vec::new();
    let mut ever_overdrawn_cnt = 0;
    let mut neg_ending_cnt = 0;
    let mut min_checking_runs = Vec::with_capacity(runs);
    let mut goal_counts: HashMap<String, usize> = HashMap::new();
    let mut goal_days: HashMap<String, Vec<i64>> = HashMap::new();

    for (idx, tr) in trial_results.iter().enumerate() {
        if idx == 0 {
            dates = tr.dates.clone();
        }
        min_checking_runs.push(tr.lowest_checking);
        if tr.ever_overdrawn {
            ever_overdrawn_cnt += 1;
        }
        if tr.nw.last().copied().unwrap_or(0.0) < 0.0 {
            neg_ending_cnt += 1;
        }
        for (gname, achieved, days_opt) in &tr.goals {
            if *achieved {
                *goal_counts.entry(gname.clone()).or_insert(0) += 1;
                if let Some(d) = days_opt {
                    goal_days.entry(gname.clone()).or_default().push(*d);
                }
            }
        }
    }

    let levels = [(5.0, "p5"), (10.0, "p10"), (25.0, "p25"), (50.0, "p50"), (75.0, "p75"), (90.0, "p90"), (95.0, "p95")];
    let mut nw_pcts: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    let mut liq_pcts: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    for &(_, label) in &levels {
        nw_pcts.insert(label.to_string(), Vec::with_capacity(total_days));
        liq_pcts.insert(label.to_string(), Vec::with_capacity(total_days));
    }

    let mut col_nw = Vec::with_capacity(runs);
    let mut col_liq = Vec::with_capacity(runs);
    for day in 0..total_days {
        col_nw.clear();
        col_liq.clear();
        for tr in &trial_results {
            if day < tr.nw.len() {
                col_nw.push(tr.nw[day]);
                col_liq.push(tr.liquid[day]);
            }
        }
        col_nw.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        col_liq.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        for &(p, label) in &levels {
            nw_pcts.get_mut(label).expect("label").push(calc_percentile(&col_nw, p));
            liq_pcts.get_mut(label).expect("label").push(calc_percentile(&col_liq, p));
        }
    }

    min_checking_runs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let min_chk_p5 = py_round_dp(calc_percentile(&min_checking_runs, 5.0), 2);

    let mut goal_stats = Vec::with_capacity(scenario.goals.len());
    for g in &scenario.goals {
        let achieved_cnt = goal_counts.get(&g.name).copied().unwrap_or(0);
        let prob = py_round_dp(achieved_cnt as f64 / runs as f64, 4);
        let (med_days, med_date) = if let Some(list) = goal_days.get_mut(&g.name) {
            if list.is_empty() {
                (None, None)
            } else {
                list.sort_unstable();
                let mid = list.len() / 2;
                let med = if list.len() % 2 == 1 {
                    list[mid]
                } else {
                    py_round_dp((list[mid - 1] + list[mid]) as f64 / 2.0, 0) as i64
                };
                (Some(med), Some((scenario.start + Duration::days(med)).to_string()))
            }
        } else {
            (None, None)
        };
        goal_stats.push(MonteCarloGoalStat {
            name: g.name.clone(),
            prob_achieved: prob,
            median_achieved_date: med_date,
            median_days_to_achieve: med_days,
        });
    }

    Ok(MonteCarloResult {
        num_runs: runs,
        days: total_days,
        dates,
        net_worth_percentiles: nw_pcts,
        liquid_net_worth_percentiles: liq_pcts,
        prob_ever_overdrawn: py_round_dp(ever_overdrawn_cnt as f64 / runs as f64, 4),
        prob_negative_ending_net_worth: py_round_dp(neg_ending_cnt as f64 / runs as f64, 4),
        min_checking_p5: min_chk_p5,
        goal_stats,
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BacktestCohort {
    pub start_year: i32,
    pub ending_net_worth: f64,
    pub min_net_worth: f64,
    pub ending_liquid: f64,
    pub succeeded: bool,
    pub goals_achieved: usize,
    pub goals_total: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BacktestResult {
    pub stock_weight: f64,
    pub horizon_years: usize,
    pub total_cohorts: usize,
    pub successful_cohorts: usize,
    pub success_rate: f64,
    pub data_source: String,
    pub p10_ending_nw: f64,
    pub median_ending_nw: f64,
    pub p90_ending_nw: f64,
    pub worst_year: i32,
    pub worst_ending_nw: f64,
    pub best_year: i32,
    pub best_ending_nw: f64,
    pub cohorts: Vec<BacktestCohort>,
}

fn build_cohort_scenario(scenario: &ScenarioModel, start_idx: usize, horizon_years: usize, stock_weight: f64) -> ScenarioModel {
    let mut cohort = scenario.clone();
    let total_rows = HISTORICAL_ANNUAL_RETURNS.len();
    let total_days = cohort.days.unwrap_or(1).max(1) as i64;
    let sim_end = cohort.end.unwrap_or_else(|| cohort.start + Duration::days(total_days - 1));

    let mut steps = Vec::with_capacity(horizon_years);
    for year_offset in 0..horizon_years {
        let y_off = year_offset as i32;
        let step_start = if year_offset == 0 {
            cohort.start
        } else {
            NaiveDate::from_ymd_opt(cohort.start.year() + y_off, cohort.start.month(), cohort.start.day().min(28)).expect("valid step start")
        };
        let next_start = NaiveDate::from_ymd_opt(cohort.start.year() + y_off + 1, cohort.start.month(), cohort.start.day().min(28)).expect("valid next start");
        let step_end = sim_end.min(next_start - Duration::days(1));
        if step_start > sim_end {
            break;
        }
        let (_, eq_ret, bond_ret) = HISTORICAL_ANNUAL_RETURNS[(start_idx + year_offset) % total_rows];
        let blended = py_round_dp(stock_weight * eq_ret + (1.0 - stock_weight) * bond_ret, 6);
        steps.push(RateStepModel {
            start: step_start,
            end: Some(step_end),
            rate: blended,
            volatility: Some(0.0),
        });
    }

    for acc in cohort.accounts.values_mut() {
        if is_investment_kind(&acc.kind) {
            acc.rate_steps = steps.clone();
            acc.volatility = 0.0;
        }
    }
    cohort
}

fn evaluate_cohort(scenario: &ScenarioModel, start_idx: usize, horizon_years: usize, stock_weight: f64, cancel_flag: Option<&AtomicBool>) -> Result<BacktestCohort, SimError> {
    let cohort_model = build_cohort_scenario(scenario, start_idx, horizon_years, stock_weight);
    let ledger = run_simulation_cancellable(&cohort_model, false, cancel_flag)?;
    let start_year = HISTORICAL_ANNUAL_RETURNS[start_idx].0;
    if ledger.daily_records.is_empty() {
        return Ok(BacktestCohort {
            start_year,
            ending_net_worth: 0.0,
            min_net_worth: 0.0,
            ending_liquid: 0.0,
            succeeded: true,
            goals_achieved: 0,
            goals_total: ledger.goal_results.len(),
        });
    }
    let start_nw = ledger.daily_records.first().map(|r| r.total_net_worth).unwrap_or(0.0);
    let ending_nw = ledger.daily_records.last().map(|r| r.total_net_worth).unwrap_or(0.0);
    let min_nw = ledger.daily_records.iter().map(|r| r.total_net_worth).fold(f64::INFINITY, f64::min);
    let ending_liquid = ledger.daily_records.last().map(|r| r.liquid_net_worth).unwrap_or(0.0);
    let goals_total = ledger.goal_results.len();
    let goals_achieved = ledger.goal_results.iter().filter(|g| g.achieved).count();
    let solvent = ending_nw >= 0.0 && (if start_nw >= 0.0 { min_nw >= 0.0 } else { true });
    let succeeded = solvent && (if goals_total > 0 { goals_achieved == goals_total } else { ending_nw > 0.0 });
    Ok(BacktestCohort {
        start_year,
        ending_net_worth: py_round_dp(ending_nw, 2),
        min_net_worth: py_round_dp(min_nw, 2),
        ending_liquid: py_round_dp(ending_liquid, 2),
        succeeded,
        goals_achieved,
        goals_total,
    })
}

/// Replay NYU Stern historical return cohorts across all eligible starting years.
pub fn run_historical_backtest(
    scenario: &ScenarioModel,
    stock_weight: f64,
    cancel_flag: Option<&AtomicBool>,
) -> Result<BacktestResult, String> {
    if !(0.0..=1.0).contains(&stock_weight) {
        return Err("stock_weight must be between 0.0 and 1.0.".to_string());
    }
    let total_days = scenario.days.unwrap_or(365).max(1) as f64;
    let horizon_years = (total_days / 365.25).ceil().max(1.0) as usize;
    let total_rows = HISTORICAL_ANNUAL_RETURNS.len();
    let cohort_count = if horizon_years <= total_rows { total_rows - horizon_years + 1 } else { total_rows };

    let mut cohorts: Vec<BacktestCohort> = {
        #[cfg(not(target_arch = "wasm32"))]
        {
            (0..cohort_count)
                .into_par_iter()
                .map(|idx| evaluate_cohort(scenario, idx, horizon_years, stock_weight, cancel_flag))
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| e.to_string())?
        }
        #[cfg(target_arch = "wasm32")]
        {
            let mut out = Vec::with_capacity(cohort_count);
            for idx in 0..cohort_count {
                out.push(evaluate_cohort(scenario, idx, horizon_years, stock_weight, cancel_flag).map_err(|e| e.to_string())?);
            }
            out
        }
    };

    cohorts.sort_by_key(|c| c.start_year);
    let successful_cohorts = cohorts.iter().filter(|c| c.succeeded).count();
    let success_rate = py_round_dp(successful_cohorts as f64 / cohorts.len().max(1) as f64, 4);
    let mut ending_vals: Vec<f64> = cohorts.iter().map(|c| c.ending_net_worth).collect();
    ending_vals.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let worst = cohorts.iter().min_by(|a, b| a.ending_net_worth.partial_cmp(&b.ending_net_worth).unwrap_or(std::cmp::Ordering::Equal)).cloned().expect("non-empty cohorts");
    let best = cohorts.iter().max_by(|a, b| a.ending_net_worth.partial_cmp(&b.ending_net_worth).unwrap_or(std::cmp::Ordering::Equal)).cloned().expect("non-empty cohorts");

    Ok(BacktestResult {
        stock_weight: py_round_dp(stock_weight, 4),
        horizon_years,
        total_cohorts: cohorts.len(),
        successful_cohorts,
        success_rate,
        data_source: HISTORICAL_DATA_SOURCE.to_string(),
        p10_ending_nw: py_round_dp(calc_percentile(&ending_vals, 10.0), 2),
        median_ending_nw: py_round_dp(calc_percentile(&ending_vals, 50.0), 2),
        p90_ending_nw: py_round_dp(calc_percentile(&ending_vals, 90.0), 2),
        worst_year: worst.start_year,
        worst_ending_nw: worst.ending_net_worth,
        best_year: best.start_year,
        best_ending_nw: best.ending_net_worth,
        cohorts,
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComparisonRow {
    pub scenario: String,
    pub ending_net_worth: f64,
    pub delta_vs_baseline: f64,
    pub lowest_checking: f64,
    pub fi_date: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComparisonResult {
    pub table: Vec<ComparisonRow>,
    pub baseline_name: String,
    pub daily_dates: BTreeMap<String, Vec<NaiveDate>>,
    pub daily_net_worths: BTreeMap<String, Vec<f64>>,
    pub scenario_metrics: IndexMap<String, Metrics>,
}

/// Simulate multiple scenarios side by side and compute deltas vs first scenario.
pub fn compare_scenarios(named: &IndexMap<String, ScenarioModel>) -> Result<ComparisonResult, SimError> {
    let baseline_name = named.keys().next().cloned().unwrap_or_default();
    let mut rows = Vec::with_capacity(named.len());
    let mut daily_dates = BTreeMap::new();
    let mut daily_net_worths = BTreeMap::new();
    let mut scenario_metrics = IndexMap::new();
    let mut baseline_ending_nw = 0.0;

    for (idx, (name, scen)) in named.iter().enumerate() {
        let ledger = run_simulation(scen, true)?;
        let dates: Vec<NaiveDate> = ledger.daily_records.iter().map(|r| r.date).collect();
        let nws: Vec<f64> = ledger.daily_records.iter().map(|r| r.total_net_worth).collect();
        daily_dates.insert(name.clone(), dates);
        daily_net_worths.insert(name.clone(), nws);
        let ending_nw = ledger.metrics.net_worth.as_ref().map(|n| n.ending).unwrap_or(0.0);
        let lowest_chk = ledger.metrics.liquidity.as_ref().map(|l| l.lowest_checking).unwrap_or(0.0);
        scenario_metrics.insert(name.clone(), ledger.metrics.clone());
        let delta_nw = if idx == 0 {
            baseline_ending_nw = ending_nw;
            0.0
        } else {
            py_round_dp(ending_nw - baseline_ending_nw, 2)
        };
        let fi_date = ledger
            .goal_results
            .iter()
            .find(|g| matches!(g.kind.as_str(), "financial_independence" | "coast_fire") && g.achieved)
            .and_then(|g| g.achieved_date.clone())
            .unwrap_or_else(|| "Not Reached".to_string());
        rows.push(ComparisonRow {
            scenario: name.clone(),
            ending_net_worth: ending_nw,
            delta_vs_baseline: delta_nw,
            lowest_checking: lowest_chk,
            fi_date,
        });
    }

    Ok(ComparisonResult {
        table: rows,
        baseline_name,
        daily_dates,
        daily_net_worths,
        scenario_metrics,
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SensitivityRow {
    pub lever: String,
    pub category: String,
    pub baseline_val: Option<f64>,
    pub low_ending_nw: f64,
    pub high_ending_nw: f64,
    pub spread: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SensitivityResult {
    pub table: Vec<SensitivityRow>,
    pub baseline_ending_nw: f64,
    pub levers_tested: Vec<String>,
}

/// Perturb salary, category expenses, returns, and 401k deferrals to build tornado chart data.
pub fn run_sensitivity_analysis(scenario: &ScenarioModel, delta_pct: f64) -> Result<SensitivityResult, SimError> {
    let base_ledger = run_simulation(scenario, true)?;
    let base_ending = base_ledger.metrics.net_worth.as_ref().map(|n| n.ending).unwrap_or(0.0);
    let mut rows = Vec::new();
    let mut levers = Vec::new();

    if !scenario.paychecks.is_empty() {
        let mut low = scenario.clone();
        let mut high = scenario.clone();
        for pc in &mut low.paychecks {
            if let Some(sal) = pc.annual_salary.as_mut() {
                *sal *= 1.0 - delta_pct;
            }
        }
        for pc in &mut high.paychecks {
            if let Some(sal) = pc.annual_salary.as_mut() {
                *sal *= 1.0 + delta_pct;
            }
        }
        let low_nw = run_simulation(&low, true)?.metrics.net_worth.map(|n| n.ending).unwrap_or(0.0);
        let high_nw = run_simulation(&high, true)?.metrics.net_worth.map(|n| n.ending).unwrap_or(0.0);
        levers.push("Salary Income".to_string());
        rows.push(SensitivityRow {
            lever: "Salary Income".to_string(),
            category: "income".to_string(),
            baseline_val: scenario.paychecks[0].annual_salary,
            low_ending_nw: py_round_dp(low_nw, 2),
            high_ending_nw: py_round_dp(high_nw, 2),
            spread: py_round_dp((high_nw - low_nw).abs(), 2),
        });
    }

    let cats: BTreeSet<String> = scenario
        .flows
        .iter()
        .filter(|f| f.flow_type == "expense")
        .filter_map(|f| f.category.clone())
        .collect();
    for cat in cats {
        let mut low = scenario.clone();
        let mut high = scenario.clone();
        for f in &mut low.flows {
            if f.category.as_deref() == Some(cat.as_str()) {
                if let Some(fx) = f.amount.fixed.as_mut() {
                    *fx *= 1.0 - delta_pct;
                }
            }
        }
        for f in &mut high.flows {
            if f.category.as_deref() == Some(cat.as_str()) {
                if let Some(fx) = f.amount.fixed.as_mut() {
                    *fx *= 1.0 + delta_pct;
                }
            }
        }
        let low_exp_nw = run_simulation(&low, true)?.metrics.net_worth.map(|n| n.ending).unwrap_or(0.0);
        let high_exp_nw = run_simulation(&high, true)?.metrics.net_worth.map(|n| n.ending).unwrap_or(0.0);
        let lever = format!("Spending: {cat}");
        levers.push(lever.clone());
        rows.push(SensitivityRow {
            lever,
            category: cat,
            baseline_val: None,
            low_ending_nw: py_round_dp(high_exp_nw, 2),
            high_ending_nw: py_round_dp(low_exp_nw, 2),
            spread: py_round_dp((low_exp_nw - high_exp_nw).abs(), 2),
        });
    }

    for (acc_name, acc_cfg) in &scenario.accounts {
        let has_g = acc_cfg.annual_growth_rate > 0.0;
        let has_r = acc_cfg.expected_return.map_or(false, |r| r > 0.0);
        if has_g || has_r {
            let mut low = scenario.clone();
            let mut high = scenario.clone();
            if let Some(er) = low.accounts[acc_name].expected_return.as_mut() {
                *er = (*er - 0.01).max(0.0);
            } else {
                let g = low.accounts[acc_name].annual_growth_rate;
                low.accounts[acc_name].annual_growth_rate = (g - 0.01).max(0.0);
            }
            if let Some(er) = high.accounts[acc_name].expected_return.as_mut() {
                *er += 0.01;
            } else {
                high.accounts[acc_name].annual_growth_rate += 0.01;
            }
            let low_nw = run_simulation(&low, true)?.metrics.net_worth.map(|n| n.ending).unwrap_or(0.0);
            let high_nw = run_simulation(&high, true)?.metrics.net_worth.map(|n| n.ending).unwrap_or(0.0);
            let lever = format!("Return: {acc_name}");
            levers.push(lever.clone());
            rows.push(SensitivityRow {
                lever,
                category: "investments".to_string(),
                baseline_val: Some(acc_cfg.expected_return.unwrap_or(acc_cfg.annual_growth_rate)),
                low_ending_nw: py_round_dp(low_nw, 2),
                high_ending_nw: py_round_dp(high_nw, 2),
                spread: py_round_dp((high_nw - low_nw).abs(), 2),
            });
        }
    }

    for (idx, pc) in scenario.paychecks.iter().enumerate() {
        if let Some(ret) = &pc.retirement_401k {
            if ret.enabled {
                let mut low = scenario.clone();
                let mut high = scenario.clone();
                if let Some(r) = low.paychecks[idx].retirement_401k.as_mut() {
                    r.traditional_pct = (ret.traditional_pct - 0.02).max(0.0);
                }
                if let Some(r) = high.paychecks[idx].retirement_401k.as_mut() {
                    r.traditional_pct = (ret.traditional_pct + 0.02).min(1.0);
                }
                let low_nw = run_simulation(&low, true)?.metrics.net_worth.map(|n| n.ending).unwrap_or(0.0);
                let high_nw = run_simulation(&high, true)?.metrics.net_worth.map(|n| n.ending).unwrap_or(0.0);
                let lever = format!("401k Deferral: {}", pc.name);
                levers.push(lever.clone());
                rows.push(SensitivityRow {
                    lever,
                    category: "retirement".to_string(),
                    baseline_val: Some(ret.traditional_pct),
                    low_ending_nw: py_round_dp(low_nw, 2),
                    high_ending_nw: py_round_dp(high_nw, 2),
                    spread: py_round_dp((high_nw - low_nw).abs(), 2),
                });
            }
        }
    }

    rows.sort_by(|a, b| b.spread.partial_cmp(&a.spread).unwrap_or(std::cmp::Ordering::Equal));
    Ok(SensitivityResult {
        table: rows,
        baseline_ending_nw: base_ending,
        levers_tested: levers,
    })
}

/// Evaluate parameter grid sweep across scenario overrides.
pub fn run_sensitivity_grid(base_path: &Path, param_name: &str, values: &[f64]) -> Result<Vec<BTreeMap<String, serde_json::Value>>, String> {
    let mut rows = Vec::with_capacity(values.len());
    for &val in values {
        let override_arg = format!("{param_name}={val}");
        let scen = load_scenario_from_path(base_path, Some(&[override_arg]))?;
        let ledger = run_simulation(&scen, true).map_err(|e| e.to_string())?;
        let ending_nw = ledger.metrics.net_worth.as_ref().map(|n| n.ending).unwrap_or(0.0);
        let achieved = ledger.goal_results.iter().filter(|g| g.achieved).count();
        let mut row = BTreeMap::new();
        row.insert(param_name.to_string(), serde_json::json!(val));
        row.insert("ending_net_worth".to_string(), serde_json::json!(ending_nw));
        row.insert("goals_achieved".to_string(), serde_json::json!(achieved));
        row.insert("total_goals".to_string(), serde_json::json!(ledger.goal_results.len()));
        for g in &ledger.goal_results {
            row.insert(format!("goal_{}_achieved", g.name), serde_json::json!(g.achieved));
        }
        rows.push(row);
    }
    Ok(rows)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchRow {
    pub scenario: String,
    pub total_net_worth: f64,
    pub liquid_net_worth: f64,
    pub savings_rate: f64,
    pub lowest_checking: f64,
    pub goals_achieved: usize,
}

/// Run a batch of scenario files and extract summary metrics.
pub fn run_batch(paths: &[std::path::PathBuf]) -> Result<Vec<BatchRow>, String> {
    let mut rows = Vec::with_capacity(paths.len());
    for path in paths {
        let scen = load_scenario_from_path(path, None)?;
        let ledger = run_simulation(&scen, true).map_err(|e| e.to_string())?;
        let nw = ledger.metrics.net_worth.as_ref();
        let cf = ledger.metrics.cashflow.as_ref();
        let liq = ledger.metrics.liquidity.as_ref();
        let goals_achieved = ledger.goal_results.iter().filter(|g| g.achieved).count();
        rows.push(BatchRow {
            scenario: path.file_name().and_then(|n| n.to_str()).unwrap_or("scenario.yaml").to_string(),
            total_net_worth: nw.map(|n| n.ending).unwrap_or(0.0),
            liquid_net_worth: nw.map(|n| n.ending_liquid).unwrap_or(0.0),
            savings_rate: cf.map(|c| c.savings_rate).unwrap_or(0.0),
            lowest_checking: liq.map(|l| l.lowest_checking).unwrap_or(0.0),
            goals_achieved,
        });
    }
    Ok(rows)
}
