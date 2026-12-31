use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::analytics::{
    compare_scenarios, run_historical_backtest, run_monte_carlo, run_sensitivity_analysis,
    simulate_historical_crisis,
};
use crate::charts::{
    humanize_account_label, render_balances_svg, render_cashflow_svg, render_comparison_svg,
    render_compounding_svg, render_monte_carlo_svg, render_net_worth_svg, render_tornado_svg,
};
use crate::engine::run_simulation;
use crate::ledger::{calc_category_summary, calc_monthly_rollup};
use crate::tax_tables::{default_tax_year, list_state_presets, supported_years};
use crate::types::{
    default_scenario_titles, embedded_scenario_yaml, parse_scenario_yaml, ScenarioModel,
};
use crate::validation::validate_scenario_yaml_str;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SimRequest {
    pub scenario_name: Option<String>,
    pub scenario_json: Option<ScenarioModel>,
    pub yaml_text: Option<String>,
    pub days: Option<i32>,
    #[serde(default)]
    pub real_dollars: bool,
    #[serde(default)]
    pub dark: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct McRequest {
    pub scenario_name: Option<String>,
    pub scenario_json: Option<ScenarioModel>,
    pub yaml_text: Option<String>,
    pub days: Option<i32>,
    #[serde(default = "default_mc_runs")]
    pub num_runs: usize,
    #[serde(default)]
    pub real_dollars: bool,
    #[serde(default)]
    pub dark: bool,
}

fn default_mc_runs() -> usize {
    100
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BacktestRequest {
    pub scenario_name: Option<String>,
    pub scenario_json: Option<ScenarioModel>,
    pub yaml_text: Option<String>,
    pub days: Option<i32>,
    #[serde(default = "default_stock_weight")]
    pub stock_weight: f64,
}

fn default_stock_weight() -> f64 {
    0.8
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CrisisRequest {
    pub scenario_name: Option<String>,
    pub scenario_json: Option<ScenarioModel>,
    pub yaml_text: Option<String>,
    pub days: Option<i32>,
    #[serde(default = "default_crisis_type")]
    pub crisis_type: String,
}

fn default_crisis_type() -> String {
    "2008_gfc".to_string()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompareRequest {
    pub scenario_names: Vec<String>,
    pub custom_scenario: Option<ScenarioModel>,
    pub custom_label: Option<String>,
    #[serde(default)]
    pub real_dollars: bool,
    #[serde(default)]
    pub dark: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountSeriesMeta {
    pub key: String,
    pub label: String,
    pub kind: String,
}

fn resolve_scenario(
    scenario_name: Option<&str>,
    scenario_json: Option<ScenarioModel>,
    yaml_text: Option<&str>,
    days_override: Option<i32>,
) -> Result<ScenarioModel, String> {
    let mut scen = if let Some(mut model) = scenario_json {
        model.end = None;
        model.normalize_and_validate()?;
        model
    } else if let Some(ytext) = yaml_text {
        parse_scenario_yaml(ytext, None, None)?
    } else if let Some(name) = scenario_name {
        let embedded = embedded_scenario_yaml(name)
            .ok_or_else(|| format!("Unknown bundled scenario '{name}'"))?;
        parse_scenario_yaml(embedded, None, None)?
    } else {
        return Err("No scenario specification supplied.".to_string());
    };
    if let Some(d) = days_override.filter(|&v| v >= 1) {
        scen.days = Some(d);
        scen.end = None;
        scen.normalize_and_validate()?;
    }
    Ok(scen)
}

/// Serialize bundled scenarios, studio details, and US state/tax presets as JSON.
pub fn presets_catalog_json() -> String {
    let titles = default_scenario_titles();
    let mut scenarios = Vec::new();
    let mut details = BTreeMap::new();

    for (file, title) in &titles {
        if let Some(raw_yaml) = embedded_scenario_yaml(file) {
            if let Ok(model) = parse_scenario_yaml(raw_yaml, None, None) {
                scenarios.push(serde_json::json!({
                    "name": file,
                    "title": title,
                    "days": model.days.unwrap_or(365),
                }));
                details.insert(
                    (*file).to_string(),
                    serde_json::json!({
                        "config": model,
                        "yamlText": raw_yaml,
                    }),
                );
            }
        }
    }

    let state_presets: Vec<serde_json::Value> = list_state_presets()
        .into_iter()
        .map(|p| {
            serde_json::json!({
                "code": p.code,
                "name": p.name,
                "taxYear": p.tax_year,
                "source": p.source,
            })
        })
        .collect();

    serde_json::json!({
        "scenarios": scenarios,
        "details": details,
        "statePresets": state_presets,
        "defaultTaxYear": default_tax_year(),
        "supportedTaxYears": supported_years(),
    })
    .to_string()
}

/// Parse and normalize YAML string into ScenarioModel JSON.
pub fn parse_yaml_to_json(yaml_text: &str) -> Result<String, String> {
    let model = parse_scenario_yaml(yaml_text, None, None)?;
    serde_json::to_string(&model).map_err(|e| e.to_string())
}

/// Convert ScenarioModel JSON into JSON-encoded formatted YAML string.
pub fn scenario_json_to_yaml(scenario_json: &str) -> Result<String, String> {
    let mut model: ScenarioModel =
        serde_json::from_str(scenario_json).map_err(|e| format!("Invalid scenario JSON: {e}"))?;
    model.normalize_and_validate()?;
    let yaml_str = serde_yaml_ng::to_string(&model).map_err(|e| format!("YAML serialize error: {e}"))?;
    serde_json::to_string(&yaml_str).map_err(|e| e.to_string())
}

/// Validate YAML string and return `{ ok, errors }` JSON.
pub fn validate_yaml_json(yaml_text: &str) -> String {
    let errors = validate_scenario_yaml_str(yaml_text, None);
    serde_json::json!({
        "ok": errors.is_empty(),
        "errors": errors,
    })
    .to_string()
}

/// Run simulation request JSON and return full metrics, ledger, daily snapshots, and SVGs.
pub fn simulate_api(req_json: &str) -> Result<String, String> {
    let req: SimRequest = serde_json::from_str(req_json).map_err(|e| format!("Bad request JSON: {e}"))?;
    let scen = resolve_scenario(
        req.scenario_name.as_deref(),
        req.scenario_json,
        req.yaml_text.as_deref(),
        req.days,
    )?;
    let mut ledger = run_simulation(&scen, true).map_err(|e| e.to_string())?;
    if req.real_dollars {
        ledger.convert_to_real_dollars(&scen);
    }

    let account_meta: Vec<AccountSeriesMeta> = scen
        .accounts
        .iter()
        .map(|(k, cfg)| AccountSeriesMeta {
            key: k.clone(),
            label: humanize_account_label(k),
            kind: cfg.kind.clone(),
        })
        .collect();

    let payload = serde_json::json!({
        "scenario": scen,
        "accountMeta": account_meta,
        "metrics": ledger.metrics,
        "goalResults": ledger.goal_results,
        "dailyRecords": ledger.daily_records,
        "records": ledger.records,
        "monthlyRollup": calc_monthly_rollup(&ledger),
        "categorySummary": calc_category_summary(&ledger),
        "charts": {
            "balancesSvg": render_balances_svg(&ledger, req.dark),
            "netWorthSvg": render_net_worth_svg(&ledger, req.dark),
            "cashflowSvg": render_cashflow_svg(&ledger, req.dark),
            "compoundingSvg": render_compounding_svg(&ledger, req.dark),
        },
        "ledgerCsv": ledger.to_ledger_csv(),
        "dailyCsv": ledger.to_daily_csv(),
    });
    Ok(payload.to_string())
}

/// Run Monte Carlo request JSON and return percentile bands + SVG fan chart.
pub fn monte_carlo_api(req_json: &str) -> Result<String, String> {
    let req: McRequest = serde_json::from_str(req_json).map_err(|e| format!("Bad MC JSON: {e}"))?;
    let scen = resolve_scenario(
        req.scenario_name.as_deref(),
        req.scenario_json,
        req.yaml_text.as_deref(),
        req.days,
    )?;
    let mc = run_monte_carlo(&scen, req.num_runs.clamp(5, 2000), req.real_dollars, None)
        .map_err(|e| e.to_string())?;
    let svg = render_monte_carlo_svg(&mc, req.dark);
    Ok(serde_json::json!({
        "result": mc,
        "svg": svg,
    })
    .to_string())
}

/// Run sensitivity tornado request JSON and return impacts + SVG chart.
pub fn sensitivity_api(req_json: &str) -> Result<String, String> {
    let req: SimRequest = serde_json::from_str(req_json).map_err(|e| format!("Bad request JSON: {e}"))?;
    let scen = resolve_scenario(
        req.scenario_name.as_deref(),
        req.scenario_json,
        req.yaml_text.as_deref(),
        req.days,
    )?;
    let sens = run_sensitivity_analysis(&scen, 0.10).map_err(|e| e.to_string())?;
    let svg = render_tornado_svg(&sens, req.dark);
    Ok(serde_json::json!({
        "result": sens,
        "svg": svg,
    })
    .to_string())
}

/// Run NYU Stern historical backtest request JSON.
pub fn backtest_api(req_json: &str) -> Result<String, String> {
    let req: BacktestRequest = serde_json::from_str(req_json).map_err(|e| format!("Bad backtest JSON: {e}"))?;
    let scen = resolve_scenario(
        req.scenario_name.as_deref(),
        req.scenario_json,
        req.yaml_text.as_deref(),
        req.days,
    )?;
    let bt = run_historical_backtest(&scen, req.stock_weight, None)?;
    Ok(serde_json::json!({ "result": bt }).to_string())
}

/// Run historical crisis stress test request JSON.
pub fn crisis_api(req_json: &str) -> Result<String, String> {
    let req: CrisisRequest = serde_json::from_str(req_json).map_err(|e| format!("Bad crisis JSON: {e}"))?;
    let scen = resolve_scenario(
        req.scenario_name.as_deref(),
        req.scenario_json,
        req.yaml_text.as_deref(),
        req.days,
    )?;
    let summary = simulate_historical_crisis(&scen, &req.crisis_type)?;
    Ok(serde_json::json!({ "summary": summary }).to_string())
}

/// Compare multiple bundled + optional Studio scenarios side by side.
pub fn compare_api(req_json: &str) -> Result<String, String> {
    let req: CompareRequest = serde_json::from_str(req_json).map_err(|e| format!("Bad compare JSON: {e}"))?;
    let titles = default_scenario_titles();
    let mut named: IndexMap<String, ScenarioModel> = IndexMap::new();
    for raw_name in &req.scenario_names {
        let embedded = embedded_scenario_yaml(raw_name)
            .ok_or_else(|| format!("Unknown scenario '{raw_name}'"))?;
        let scen = parse_scenario_yaml(embedded, None, None)?;
        let label = titles.get(raw_name.as_str()).copied().unwrap_or(raw_name.as_str()).to_string();
        named.insert(label, scen);
    }
    if let Some(mut custom) = req.custom_scenario {
        custom.normalize_and_validate()?;
        let label = req.custom_label.unwrap_or_else(|| "Scenario Studio".to_string());
        named.insert(label, custom);
    }
    if named.is_empty() {
        return Err("Select at least one scenario to compare.".to_string());
    }
    let comp = compare_scenarios(&named).map_err(|e| e.to_string())?;
    let _ = req.real_dollars;
    let svg = render_comparison_svg(&comp, req.dark);
    Ok(serde_json::json!({
        "result": comp,
        "svg": svg,
    })
    .to_string())
}
