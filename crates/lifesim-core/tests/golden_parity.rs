use lifesim_core::{
    compare_scenarios, run_historical_backtest, run_monte_carlo, run_sensitivity_analysis,
    run_simulation, simulate_historical_crisis, validate_scenario_yaml_str,
    list_bundled_scenarios, load_scenario_from_path, embedded_scenario_yaml, parse_scenario_yaml,
};
use indexmap::IndexMap;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Instant;

#[derive(Deserialize)]
struct GoldenFixture {
    scenarios_det: BTreeMap<String, GoldenScenario>,
    coast_backtest: GoldenBacktest,
}

#[derive(Deserialize)]
struct GoldenScenario {
    days: usize,
    summary: GoldenSummary,
    samples: Vec<BTreeMap<String, serde_json::Value>>,
}

#[derive(Deserialize)]
struct GoldenSummary {
    net_worth: GoldenNetWorth,
}

#[derive(Deserialize)]
struct GoldenNetWorth {
    starting: f64,
    ending: f64,
    ending_liquid: f64,
}

#[derive(Deserialize)]
struct GoldenBacktest {
    stock_weight: f64,
    horizon_years: usize,
    total_cohorts: usize,
    successful_cohorts: usize,
    success_rate: f64,
    p10_ending_nw: f64,
    median_ending_nw: f64,
    p90_ending_nw: f64,
    worst_year: i32,
    worst_ending_nw: f64,
    best_year: i32,
    best_ending_nw: f64,
}

fn fixture_data() -> GoldenFixture {
    let raw = include_str!("fixtures/golden_oracle.json");
    serde_json::from_str(raw).expect("valid golden_oracle.json")
}

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates")
        .parent()
        .expect("root")
        .to_path_buf()
}

#[test]
fn test_all_11_scenarios_match_python_golden_within_1_cent() {
    let fixture = fixture_data();
    let root = repo_root();
    assert_eq!(fixture.scenarios_det.len(), 11);

    for (name, expected) in &fixture.scenarios_det {
        let norm_name = name.replace('\\', "/");
        let rel = norm_name.strip_prefix("scenarios/").unwrap_or(&norm_name);
        let path = root.join("scenarios").join(rel);
        let mut scenario = load_scenario_from_path(&path, None).unwrap_or_else(|e| panic!("load {name}: {e}"));
        for acc in scenario.accounts.values_mut() {
            acc.volatility = 0.0;
        }
        let ledger = run_simulation(&scenario, true).unwrap_or_else(|e| panic!("sim {name}: {e}"));
        assert_eq!(ledger.daily_records.len(), expected.days, "days mismatch on {name}");

        for sample in &expected.samples {
            let s_date = sample["date"].as_str().expect("sample date");
            let rec = ledger
                .daily_records
                .iter()
                .find(|r| r.date.to_string() == s_date)
                .unwrap_or_else(|| panic!("{name} missing date {s_date}"));
            let want_nw = sample["total_net_worth"].as_f64().expect("sample nw");
            if (rec.total_net_worth - want_nw).abs() > 0.01 {
                eprintln!("DIFF {name} @ {s_date}: got nw={}, want nw={want_nw}", rec.total_net_worth);
            }
            assert!(
                (rec.total_net_worth - want_nw).abs() <= 0.01,
                "{name} @ {s_date} net worth mismatch: got {}, want {want_nw}",
                rec.total_net_worth
            );
            for (k, val) in sample {
                if let Some(v) = val.as_f64() {
                    if let Some(&bal) = rec.accounts.get(k) {
                        let within_tol = (bal - v).abs() <= 0.01;
                        assert!(within_tol, "{name} @ {s_date} entry '{k}' mismatch against target {v}");
                    }
                }
            }
        }

        let nw = ledger.metrics.net_worth.expect("net_worth metrics");
        assert!(
            (nw.starting - expected.summary.net_worth.starting).abs() <= 0.01,
            "{name} starting_nw mismatch: got {}, want {}",
            nw.starting,
            expected.summary.net_worth.starting
        );
        assert!(
            (nw.ending - expected.summary.net_worth.ending).abs() <= 0.01,
            "{name} ending_nw mismatch: got {}, want {}",
            nw.ending,
            expected.summary.net_worth.ending
        );
        assert!(
            (nw.ending_liquid - expected.summary.net_worth.ending_liquid).abs() <= 0.01,
            "{name} ending_liquid mismatch: got {}, want {}",
            nw.ending_liquid,
            expected.summary.net_worth.ending_liquid
        );
    }
}

#[test]
fn test_historical_backtest_matches_python_golden() {
    let fixture = fixture_data();
    let root = repo_root();
    let path = root.join("scenarios").join("template_coast_fire.yaml");
    let scen = load_scenario_from_path(&path, None).expect("coast fire");
    let bt = run_historical_backtest(&scen, 1.0, None).expect("backtest");

    assert!((bt.stock_weight - fixture.coast_backtest.stock_weight).abs() < 1e-6);
    assert_eq!(bt.horizon_years, fixture.coast_backtest.horizon_years);
    assert_eq!(bt.total_cohorts, fixture.coast_backtest.total_cohorts);
    assert_eq!(bt.successful_cohorts, fixture.coast_backtest.successful_cohorts);
    assert!((bt.success_rate - fixture.coast_backtest.success_rate).abs() < 1e-4);
    assert_eq!(bt.worst_year, fixture.coast_backtest.worst_year);
    assert_eq!(bt.best_year, fixture.coast_backtest.best_year);
    assert!((bt.p10_ending_nw - fixture.coast_backtest.p10_ending_nw).abs() <= 0.011, "p10: {} vs {}", bt.p10_ending_nw, fixture.coast_backtest.p10_ending_nw);
    assert!((bt.median_ending_nw - fixture.coast_backtest.median_ending_nw).abs() <= 0.011, "med: {} vs {}", bt.median_ending_nw, fixture.coast_backtest.median_ending_nw);
    assert!((bt.p90_ending_nw - fixture.coast_backtest.p90_ending_nw).abs() <= 0.011, "p90: {} vs {}", bt.p90_ending_nw, fixture.coast_backtest.p90_ending_nw);
    assert!((bt.worst_ending_nw - fixture.coast_backtest.worst_ending_nw).abs() <= 0.01);
    assert!((bt.best_ending_nw - fixture.coast_backtest.best_ending_nw).abs() <= 0.01);
}

#[test]
fn test_monte_carlo_sensitivity_compare_and_crisis() {
    let yaml_text = embedded_scenario_yaml("template_coast_fire.yaml").expect("embedded coast fire");
    assert!(validate_scenario_yaml_str(yaml_text, None).is_empty());

    let scen = parse_scenario_yaml(yaml_text, None, Some(&["days=1095".to_string()])).expect("override");
    let mc = run_monte_carlo(&scen, 25, false, None).expect("mc");
    let last = mc.days - 1;
    let p5 = mc.net_worth_percentiles["p5"][last];
    let p50 = mc.net_worth_percentiles["p50"][last];
    let p95 = mc.net_worth_percentiles["p95"][last];
    assert!(p5 <= p50 && p50 <= p95, "percentile fan ordering invalid: {p5}, {p50}, {p95}");

    let sens = run_sensitivity_analysis(&scen, 0.10).expect("sensitivity");
    assert!(!sens.table.is_empty());

    let crisis = simulate_historical_crisis(&scen, "2008_gfc").expect("crisis");
    assert_eq!(crisis.days_simulated, 1095);

    let mut cmp_map = IndexMap::new();
    cmp_map.insert("base".to_string(), scen.clone());
    let fast_scen = parse_scenario_yaml(yaml_text, None, Some(&["days=1095".to_string(), "accounts.checking.balance=25000".to_string()])).expect("alt");
    cmp_map.insert("higher_cash".to_string(), fast_scen);
    let cmp = compare_scenarios(&cmp_map).expect("compare");
    assert_eq!(cmp.table.len(), 2);
}

#[test]
fn test_10k_day_simulation_runs_fast_and_embeds_all_presets() {
    assert_eq!(list_bundled_scenarios().len(), 9);
    let yaml_text = embedded_scenario_yaml("example_fire_lifecycle.yaml").expect("embedded fire");
    let scen = parse_scenario_yaml(yaml_text, None, Some(&["days=10000".to_string()])).expect("10k");
    let t0 = Instant::now();
    let ledger = run_simulation(&scen, true).expect("10k run");
    let ms = t0.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(ledger.daily_records.len(), 10_000);
    if cfg!(not(debug_assertions)) {
        assert!(ms < 471.0, "expected faster than 471ms Python baseline in release, got {ms:.2}ms");
    }
}
